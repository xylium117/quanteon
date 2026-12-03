"""Quanteon Python SDK — Typed client for the Quanteon REST API."""

from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import Any, Dict, List, Optional


@dataclass
class QuanteonConfig:
    base_url: str = "http://localhost:8080"
    api_version: str = "v1"
    bearer_token: Optional[str] = None
    api_key: Optional[str] = None
    timeout: float = 30.0


class QuanteonClient:
    """Synchronous HTTP client for Quanteon API (zero third-party dependencies)."""

    def __init__(self, config: Optional[QuanteonConfig] = None) -> None:
        self.config = config or QuanteonConfig()

    def _request(
        self,
        method: str,
        path: str,
        body: Optional[Dict[str, Any]] = None,
        params: Optional[Dict[str, Any]] = None,
    ) -> Any:
        url = f"{self.config.base_url.rstrip('/')}/api/{self.config.api_version}{path}"
        if params:
            qs = urllib.parse.urlencode({k: v for k, v in params.items() if v is not None})
            if qs:
                url = f"{url}?{qs}"

        headers: Dict[str, str] = {"Content-Type": "application/json"}
        if self.config.bearer_token:
            headers["Authorization"] = f"Bearer {self.config.bearer_token}"
        if self.config.api_key:
            headers["X-API-Key"] = self.config.api_key

        data = json.dumps(body).encode("utf-8") if body is not None else None
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, timeout=self.config.timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            detail = exc.read().decode("utf-8", errors="replace")
            raise RuntimeError(f"Quanteon API error {exc.code}: {detail}") from exc

    def health(self) -> Dict[str, Any]:
        req = urllib.request.Request(f"{self.config.base_url.rstrip('/')}/health")
        with urllib.request.urlopen(req, timeout=self.config.timeout) as resp:
            return json.loads(resp.read().decode("utf-8"))

    # Distributions
    def list_distributions(self, page: int = 1, per_page: int = 50) -> Dict[str, Any]:
        return self._request("GET", "/distributions", params={"page": page, "per_page": per_page})

    def fit_distribution(
        self, data: List[float], candidates: List[str], method: str = "mle"
    ) -> Dict[str, Any]:
        return self._request(
            "POST", "/distributions/fit", {"data": data, "candidates": candidates, "method": method}
        )

    def sample_distribution(
        self, name: str, parameters: Dict[str, Any], n: int = 100, seed: Optional[int] = None
    ) -> Dict[str, Any]:
        return self._request(
            "POST", f"/distributions/{name}/sample", {"parameters": parameters, "n": n, "seed": seed}
        )

    # Compute
    def price_option(
        self,
        spot: float,
        strike: float,
        time: float,
        rate: float,
        volatility: float,
        option_type: str = "call",
        dividend_yield: Optional[float] = None,
    ) -> Dict[str, Any]:
        return self._request(
            "POST",
            "/compute/price",
            {
                "spot": spot,
                "strike": strike,
                "time": time,
                "rate": rate,
                "volatility": volatility,
                "option_type": option_type,
                "dividend_yield": dividend_yield,
            },
        )

    def monte_carlo(self, payload: Dict[str, Any]) -> Dict[str, Any]:
        return self._request("POST", "/compute/monte-carlo", payload)

    # Statistics
    def descriptive_stats(self, data: List[float]) -> Dict[str, Any]:
        return self._request("POST", "/stats/descriptive", {"data": data})

    # Market Data
    def get_bars(
        self, symbol: str, timeframe: str = "1d", limit: Optional[int] = None, provider: Optional[str] = None
    ) -> List[Dict[str, Any]]:
        return self._request(
            "GET",
            "/data/bars",
            params={"symbol": symbol, "timeframe": timeframe, "limit": limit, "provider": provider},
        )

    # Portfolio & Calibration & Viz & Jobs
    def optimize_portfolio(self, payload: Dict[str, Any]) -> Dict[str, Any]:
        return self._request("POST", "/portfolio/optimize", payload)

    def submit_calibration(self, model: str, data: List[float]) -> Dict[str, Any]:
        return self._request("POST", "/calibration/estimate", {"model": model, "data": data})

    def render_chart(
        self, chart_type: str, values: List[float], fmt: str = "svg", options: Optional[Dict[str, Any]] = None
    ) -> Dict[str, Any]:
        return self._request(
            "POST",
            "/viz/render",
            {"chart_type": chart_type, "data": {"values": values}, "options": options or {}, "format": fmt},
        )

    def get_job(self, job_id: str) -> Dict[str, Any]:
        return self._request("GET", f"/jobs/{job_id}")
