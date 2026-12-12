# Native runtime data

The two official [ONNX Runtime 1.32.0 CPU archives](https://github.com/microsoft/onnxruntime/releases/tag/v1.32.0) match the release digests. Both identify commit `fab30a46491a40f5e4c968b80e8a59acbbb91b53`. The [inventory](provenance.json) binds the regular library files, licences and notices. Keep provider helpers, archive symlinks, CRT files and installers outside the application.

The build script verifies both files before compilation. Place only the matching library beside the executable. The loader verifies its bytes and host policy before loading it by absolute path. Keep `ort` and `ort-sys` at 2.0.0-rc.14 with API 31.

The [runtime checks](../../../../docs/dependency-pins.md#onnx-runtime-1320) record local Windows loading and synthetic Small inference. Verify Linux loading, both clean installations and both telemetry measurements before the first release. Include both verified source archives with the release.
