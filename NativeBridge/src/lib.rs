use std::ffi::{c_char, c_float, c_int, c_void, CStr};
use std::path::PathBuf;
use std::ptr;
use std::slice;
use std::sync::Mutex;

use df::tract::{DfParams, DfTract, ReduceMask, RuntimeParams};
use ndarray::{ArrayView2, ArrayViewMut2};
use once_cell::sync::Lazy;

static LAST_GLOBAL_ERROR: Lazy<Mutex<String>> = Lazy::new(|| Mutex::new(String::new()));

struct DfnContext {
    model: DfTract,
    sample_rate: i32,
    channels: i32,
    frame_len: usize,
    in_frame: Vec<f32>,
    out_frame: Vec<f32>,
    last_error: String,
}

impl DfnContext {
    fn create(model_path: &str, sample_rate: i32, channels: i32) -> Result<Self, String> {
        if sample_rate <= 0 {
            return Err("sample_rate must be > 0".to_string());
        }
        if channels != 1 {
            return Err("only mono (channels=1) is supported".to_string());
        }

        let mut runtime = RuntimeParams::default_with_ch(channels as usize);
        runtime = runtime
            .with_atten_lim(100.0)
            .with_thresholds(-15.0, 35.0, 35.0)
            .with_post_filter(0.0)
            .with_mask_reduce(ReduceMask::MAX);

        let params =
            DfParams::new(PathBuf::from(model_path)).map_err(|e| format!("model load error: {e}"))?;
        let model = DfTract::new(params, &runtime).map_err(|e| format!("init error: {e}"))?;
        if model.sr as i32 != sample_rate {
            return Err(format!(
                "sample_rate mismatch. model expects {}, got {}",
                model.sr, sample_rate
            ));
        }

        let frame_len = model.hop_size;
        Ok(Self {
            model,
            sample_rate,
            channels,
            frame_len,
            in_frame: vec![0.0; frame_len],
            out_frame: vec![0.0; frame_len],
            last_error: String::new(),
        })
    }
}

fn set_global_error(msg: impl Into<String>) {
    if let Ok(mut g) = LAST_GLOBAL_ERROR.lock() {
        *g = msg.into();
    }
}

fn get_global_error() -> String {
    match LAST_GLOBAL_ERROR.lock() {
        Ok(g) => g.clone(),
        Err(_) => "Unknown error".to_string(),
    }
}

fn set_ctx_error(ctx: &mut DfnContext, msg: impl Into<String>) {
    ctx.last_error = msg.into();
}

fn clear_ctx_error(ctx: &mut DfnContext) {
    ctx.last_error.clear();
}

fn copy_error_to_buffer(msg: &str, buffer: *mut c_char, buffer_len: c_int) -> c_int {
    if buffer.is_null() || buffer_len <= 0 {
        return 0;
    }
    let bytes = msg.as_bytes();
    let max_len = (buffer_len as usize).saturating_sub(1);
    let written = bytes.len().min(max_len);
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr() as *const c_char, buffer, written);
        *buffer.add(written) = 0;
    }
    written as c_int
}

unsafe fn parse_cstr(ptr_in: *const c_char, field_name: &str) -> Result<String, String> {
    if ptr_in.is_null() {
        return Err(format!("{field_name} pointer is null"));
    }
    CStr::from_ptr(ptr_in)
        .to_str()
        .map(|s| s.to_string())
        .map_err(|e| format!("invalid UTF-8 in {field_name}: {e}"))
}

fn process_samples(ctx: &mut DfnContext, input: &[f32], output: &mut [f32]) -> Result<(), String> {
    if input.len() != output.len() {
        return Err("input/output length mismatch".to_string());
    }
    let frame_len = ctx.frame_len;
    let mut offset = 0usize;
    while offset < input.len() {
        let count = (input.len() - offset).min(frame_len);

        ctx.in_frame.fill(0.0);
        ctx.out_frame.fill(0.0);
        ctx.in_frame[..count].copy_from_slice(&input[offset..offset + count]);

        let noisy = ArrayView2::from_shape((ctx.channels as usize, frame_len), &ctx.in_frame)
            .map_err(|e| format!("shape error (input): {e}"))?;
        let enhanced =
            ArrayViewMut2::from_shape((ctx.channels as usize, frame_len), &mut ctx.out_frame)
                .map_err(|e| format!("shape error (output): {e}"))?;

        ctx.model
            .process(noisy, enhanced)
            .map_err(|e| format!("processing failed: {e}"))?;

        output[offset..offset + count].copy_from_slice(&ctx.out_frame[..count]);
        offset += count;
    }
    Ok(())
}

fn read_wav_mono_f32(path: &str) -> Result<(hound::WavSpec, Vec<f32>), String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|e| format!("failed to open input WAV: {e}"))?;
    let spec = reader.spec();
    if spec.channels != 1 {
        return Err(format!(
            "input WAV must be mono. got {} channel(s)",
            spec.channels
        ));
    }

    let samples = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => {
            let mut out = Vec::new();
            for s in reader.samples::<f32>() {
                out.push(s.map_err(|e| format!("wav read error: {e}"))?);
            }
            out
        }
        (hound::SampleFormat::Int, bits) if bits <= 16 => {
            let denom = (1i32 << (bits.saturating_sub(1) as i32)) as f32;
            let mut out = Vec::new();
            for s in reader.samples::<i16>() {
                let v = s.map_err(|e| format!("wav read error: {e}"))? as f32;
                out.push(v / denom);
            }
            out
        }
        (hound::SampleFormat::Int, bits) if bits <= 32 => {
            let denom = (1i64 << (bits.saturating_sub(1) as i64)) as f32;
            let mut out = Vec::new();
            for s in reader.samples::<i32>() {
                let v = s.map_err(|e| format!("wav read error: {e}"))? as f32;
                out.push(v / denom);
            }
            out
        }
        _ => {
            return Err(format!(
                "unsupported WAV format: {:?} {}-bit",
                spec.sample_format, spec.bits_per_sample
            ))
        }
    };
    Ok((spec, samples))
}

fn write_wav_mono_f32(path: &str, sample_rate: u32, samples: &[f32]) -> Result<(), String> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer =
        hound::WavWriter::create(path, spec).map_err(|e| format!("failed to create WAV: {e}"))?;
    for s in samples {
        writer
            .write_sample(*s)
            .map_err(|e| format!("wav write error: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("failed to finalize WAV: {e}"))?;
    Ok(())
}

#[no_mangle]
pub unsafe extern "C" fn dfn_create(
    model_path: *const c_char,
    sample_rate: c_int,
    channels: c_int,
) -> *mut c_void {
    let model_path = match parse_cstr(model_path, "model_path") {
        Ok(p) => p,
        Err(e) => {
            set_global_error(e);
            return ptr::null_mut();
        }
    };

    match DfnContext::create(&model_path, sample_rate, channels) {
        Ok(ctx) => {
            set_global_error("");
            Box::into_raw(Box::new(ctx)) as *mut c_void
        }
        Err(e) => {
            set_global_error(e);
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn dfn_destroy(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let _ = Box::from_raw(ctx as *mut DfnContext);
}

#[no_mangle]
pub unsafe extern "C" fn dfn_process_f32(
    ctx: *mut c_void,
    input: *const c_float,
    sample_count: c_int,
    output: *mut c_float,
) -> c_int {
    if ctx.is_null() || input.is_null() || output.is_null() {
        return -1;
    }
    if sample_count <= 0 {
        return -2;
    }

    let ctx = &mut *(ctx as *mut DfnContext);
    let n = sample_count as usize;
    let in_samples = slice::from_raw_parts(input, n);
    let out_samples = slice::from_raw_parts_mut(output, n);

    match process_samples(ctx, in_samples, out_samples) {
        Ok(()) => {
            clear_ctx_error(ctx);
            0
        }
        Err(e) => {
            set_ctx_error(ctx, e);
            -3
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn dfn_process_file(
    ctx: *mut c_void,
    input_path: *const c_char,
    output_path: *const c_char,
) -> c_int {
    if ctx.is_null() {
        return -1;
    }
    let ctx = &mut *(ctx as *mut DfnContext);

    let input_path = match parse_cstr(input_path, "input_path") {
        Ok(v) => v,
        Err(e) => {
            set_ctx_error(ctx, e);
            return -2;
        }
    };
    let output_path = match parse_cstr(output_path, "output_path") {
        Ok(v) => v,
        Err(e) => {
            set_ctx_error(ctx, e);
            return -2;
        }
    };

    let (spec, input) = match read_wav_mono_f32(&input_path) {
        Ok(v) => v,
        Err(e) => {
            set_ctx_error(ctx, e);
            return -3;
        }
    };
    if spec.sample_rate as i32 != ctx.sample_rate {
        set_ctx_error(
            ctx,
            format!(
                "sample_rate mismatch. input WAV is {}, model expects {}",
                spec.sample_rate, ctx.sample_rate
            ),
        );
        return -4;
    }

    let mut output = vec![0.0f32; input.len()];
    if let Err(e) = process_samples(ctx, &input, &mut output) {
        set_ctx_error(ctx, e);
        return -5;
    }

    if let Err(e) = write_wav_mono_f32(&output_path, spec.sample_rate, &output) {
        set_ctx_error(ctx, e);
        return -6;
    }

    clear_ctx_error(ctx);
    0
}

#[no_mangle]
pub unsafe extern "C" fn dfn_last_error_message(
    ctx: *mut c_void,
    buffer: *mut c_char,
    buffer_len: c_int,
) -> c_int {
    if !ctx.is_null() {
        let ctx = &mut *(ctx as *mut DfnContext);
        if !ctx.last_error.is_empty() {
            return copy_error_to_buffer(&ctx.last_error, buffer, buffer_len);
        }
    }
    copy_error_to_buffer(&get_global_error(), buffer, buffer_len)
}
