import Foundation
import deepfilternet

public enum DeepFilterNetError: Error {
    case initializationFailed(String)
    case processingFailed(String)
    case invalidInput(String)
}

public struct DeepFilterNetConfiguration: Sendable {
    public var sampleRate: Int32
    public var channels: Int32

    public init(sampleRate: Int32 = 48_000, channels: Int32 = 1) {
        self.sampleRate = sampleRate
        self.channels = channels
    }
}

// C API expected from the `deepfilternet` binary target:
//   dfn_create(model_path, sample_rate, channels) -> opaque context pointer
//   dfn_destroy(ctx)
//   dfn_process_f32(ctx, input_ptr, sample_count, output_ptr) -> 0 on success
//   dfn_process_file(ctx, input_path, output_path) -> 0 on success
//   dfn_last_error_message(ctx, buffer, buffer_len) -> written bytes
public actor DeepFilterNet {
    private var handle: UnsafeMutableRawPointer

    public init(
        modelPath: String,
        configuration: DeepFilterNetConfiguration = .init()
    ) throws {
        let ctx: UnsafeMutableRawPointer? = modelPath.withCString { modelPathPtr in
            dfn_create(modelPathPtr, configuration.sampleRate, configuration.channels)
        }

        guard let ctx else {
            throw DeepFilterNetError.initializationFailed("dfn_create returned nil")
        }

        self.handle = ctx
    }

    deinit {
        dfn_destroy(handle)
    }

    public func enhance(samples: [Float]) throws -> [Float] {
        guard !samples.isEmpty else {
            throw DeepFilterNetError.invalidInput("samples must not be empty")
        }

        var output = [Float](repeating: 0, count: samples.count)
        let result = samples.withUnsafeBufferPointer { inBuffer in
            output.withUnsafeMutableBufferPointer { outBuffer in
                dfn_process_f32(
                    handle,
                    inBuffer.baseAddress,
                    Int32(samples.count),
                    outBuffer.baseAddress
                )
            }
        }

        guard result == 0 else {
            throw DeepFilterNetError.processingFailed(lastErrorMessage())
        }

        return output
    }

    public func enhanceFile(inputURL: URL, outputURL: URL) throws {
        let result = inputURL.path.withCString { inputPtr in
            outputURL.path.withCString { outputPtr in
                dfn_process_file(handle, inputPtr, outputPtr)
            }
        }

        guard result == 0 else {
            throw DeepFilterNetError.processingFailed(lastErrorMessage())
        }
    }

    private func lastErrorMessage() -> String {
        var bytes = [CChar](repeating: 0, count: 1_024)
        let count = dfn_last_error_message(handle, &bytes, Int32(bytes.count))
        guard count > 0 else {
            return "Unknown DeepFilterNet error"
        }
        return String(cString: bytes)
    }
}
