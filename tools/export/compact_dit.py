"""Fold constant DiT conditioning before distribution; keep all weights in FP32."""

from pathlib import Path
from tempfile import TemporaryDirectory

import onnx
import onnxruntime as ort


def compact_dit(path: Path) -> None:
    # BASIC uses standard ONNX operators. Higher levels can serialize kernels specific
    # to the exporting CPU. Leave those to the runtime on the end user's machine.
    with TemporaryDirectory(dir=path.parent) as tmp:
        candidate = Path(tmp) / path.name
        opts = ort.SessionOptions()
        opts.intra_op_num_threads = 1
        opts.inter_op_num_threads = 1
        opts.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_BASIC
        opts.optimized_model_filepath = str(candidate)
        ort.InferenceSession(str(path), opts, providers=["CPUExecutionProvider"])
        model = onnx.load(candidate, load_external_data=False)
        if any(t.data_location == onnx.TensorProto.EXTERNAL for t in model.graph.initializer):
            raise ValueError("DiT must be self-contained")
        if any(n.domain not in ("", "ai.onnx") for n in model.graph.node):
            raise ValueError("non-portable operator in compact DiT")
        onnx.checker.check_model(model)
        before, after = path.stat().st_size, candidate.stat().st_size
        if after < before:
            candidate.replace(path)
            print(f"[compact] {path.name}: {before / 2**20:.2f} -> {after / 2**20:.2f} MiB")
