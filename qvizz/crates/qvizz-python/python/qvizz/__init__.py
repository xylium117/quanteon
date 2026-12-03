"""QVizz — Quantitative visualization library for Python."""

from __future__ import annotations

import json
from typing import Any

from ._qvizz import PyChart, available_backends, available_palettes


class Theme:
    """Explicit theme selector."""

    LIGHT = "light"
    DARK = "dark"


class ChartOutput:
    """Rendered chart output with Jupyter display support."""

    def __init__(self, fmt: str, content: str) -> None:
        self.format = fmt
        self.content = content

    def __str__(self) -> str:
        return self.content

    def _repr_svg_(self) -> str | None:
        return self.content if self.format == "svg" else None

    def _repr_html_(self) -> str | None:
        return self.content if self.format == "html" else None

    def to_dict(self) -> Any:
        if self.format == "plotly":
            return json.loads(self.content)
        return {"format": self.format, "content": self.content}


class Chart:
    """High-level QVizz chart wrapper backed by the Rust engine."""

    def __init__(self, chart_type: str, config: dict[str, Any] | None = None, theme: str | None = None) -> None:
        cfg: dict[str, Any] = {"chart_type": chart_type}
        if config:
            cfg.update(config)
        if theme is not None:
            cfg["theme"] = theme
        self._inner = PyChart(json.dumps(cfg))
        self._last_output: ChartOutput | None = None

    def _normalize_data(self, data: Any) -> str:
        if isinstance(data, dict) and "data_kind" in data:
            return json.dumps(data)
        if hasattr(data, "tolist"):
            data = data.tolist()
        if isinstance(data, list):
            return json.dumps({"data_kind": "numeric_array", "payload": {"values": data, "meta": {}}})
        if hasattr(data, "to_dict"):
            cols = []
            for col_name, vals in data.to_dict(orient="list").items():
                kind = "float" if all(isinstance(v, (int, float)) for v in vals) else "category"
                cols.append({"name": str(col_name), "data": {"kind": kind, "values": vals}, "meta": {}})
            return json.dumps({"data_kind": "table", "payload": {"columns": cols}})
        raise TypeError(f"Unsupported data type for QVizz: {type(data)!r}")

    def render(self, data: Any, backend: str = "svg", theme: str | None = None) -> ChartOutput:
        payload = self._normalize_data(data)
        fmt, content = self._inner.render(payload, backend, theme)
        out = ChartOutput(fmt, content)
        self._last_output = out
        return out

    def save(self, path: str, data: Any = None, backend: str = "svg", theme: str | None = None) -> None:
        out = self.render(data, backend=backend, theme=theme) if data is not None else self._last_output
        if out is None:
            raise ValueError("No data provided and no previous render output cached")
        with open(path, "w", encoding="utf-8") as f:
            f.write(out.content)

    def show(self) -> ChartOutput | None:
        return self._last_output


__all__ = ["Chart", "ChartOutput", "Theme", "available_backends", "available_palettes"]
