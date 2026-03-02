# SwiftDeepFilterNet

Native Swift wrapper for DeepFilterNet, distributed as an installable Swift Package with a bundled binary target.

## Goal

No runtime Python dependency and no external `deep-filter` CLI requirement.  
Consumers install the Swift package and get a native library (`deepfilternet.xcframework`) plus a Swift API.

## Install

Add this package URL in Xcode / SwiftPM:

`https://github.com/Danztee/SwiftDeepFilterNet`

## Usage

```swift
import SwiftDeepFilterNet

let dfn = try DeepFilterNet(modelPath: "/path/to/DeepFilterNet3_onnx.tar.gz")
let enhanced = try await dfn.enhance(samples: pcm48kMono)
```

File-based flow:

```swift
try await dfn.enhanceFile(
    inputURL: URL(fileURLWithPath: "/tmp/input.wav"),
    outputURL: URL(fileURLWithPath: "/tmp/output.wav")
)
```

## Binary Contract

`Sources/SwiftDeepFilterNet/DeepFilterNet.swift` expects these C symbols from the `deepfilternet` module:

- `dfn_create(const char *model_path, int32_t sample_rate, int32_t channels)`
- `dfn_destroy(void *ctx)`
- `dfn_process_f32(void *ctx, const float *input, int32_t sample_count, float *output)`
- `dfn_process_file(void *ctx, const char *input_path, const char *output_path)`
- `dfn_last_error_message(void *ctx, char *buffer, int32_t buffer_len)`

Return `0` for success in processing functions.

The `model_path` passed to `dfn_create` should point to a DeepFilterNet model archive such as
`DeepFilterNet3_onnx.tar.gz`.

## Release Flow

1. Build `deepfilternet.xcframework.zip` from the Rust bridge:
   `./Scripts/build_xcframework.sh`
2. Create/push a git tag (example: `1.0.0`).
3. Publish `deepfilternet.xcframework.zip` to the matching GitHub release tag.
4. Compute checksum:
   `swift package compute-checksum Binaries/deepfilternet.xcframework.zip`
5. Update `Package.swift` URL + checksum.
6. Commit and push.
7. Verify install from Xcode using the Git URL.

## Notes

- The package targets iOS 16.4+ and macOS 14.0+.
