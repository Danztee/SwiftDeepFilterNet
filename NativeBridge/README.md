# NativeBridge

Rust bridge that exposes a stable C ABI for Swift:

- `dfn_create`
- `dfn_destroy`
- `dfn_process_f32`
- `dfn_process_file`
- `dfn_last_error_message`

It uses the upstream `deep_filter` crate from DeepFilterNet and is packaged into an Apple
`xcframework` by `../Scripts/build_xcframework.sh`.

## Notes

- Input audio is mono `f32`.
- The model archive path should be a `DeepFilterNet*_onnx.tar.gz` file.
- Runtime sample rate must match the model sample rate (typically 48000 Hz).
