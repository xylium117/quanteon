package quanteon

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// Client is a Go client for the Quanteon REST API.
type Client struct {
	BaseURL     string
	APIVersion  string
	BearerToken string
	APIKey      string
	HTTP        *http.Client
}

// NewClient creates a new Quanteon API client.
func NewClient(baseURL string) *Client {
	return &Client{
		BaseURL:    strings.TrimRight(baseURL, "/"),
		APIVersion: "v1",
		HTTP:       &http.Client{Timeout: 30 * time.Second},
	}
}

func (c *Client) do(method, path string, body any, out any) error {
	var reader io.Reader
	if body != nil {
		b, err := json.Marshal(body)
		if err != nil {
			return err
		}
		reader = bytes.NewReader(b)
	}
	req, err := http.NewRequest(method, fmt.Sprintf("%s/api/%s%s", c.BaseURL, c.APIVersion, path), reader)
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	if c.BearerToken != "" {
		req.Header.Set("Authorization", "Bearer "+c.BearerToken)
	}
	if c.APIKey != "" {
		req.Header.Set("X-API-Key", c.APIKey)
	}

	resp, err := c.HTTP.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()

	raw, err := io.ReadAll(resp.Body)
	if err != nil {
		return err
	}
	if resp.StatusCode >= 400 {
		return fmt.Errorf("quanteon api error %d: %s", resp.StatusCode, string(raw))
	}
	if out != nil {
		return json.Unmarshal(raw, out)
	}
	return nil
}

func (c *Client) ListDistributions(page, perPage int) (map[string]any, error) {
	var res map[string]any
	err := c.do(http.MethodGet, fmt.Sprintf("/distributions?page=%d&per_page=%d", page, perPage), nil, &res)
	return res, err
}

func (c *Client) PriceOption(payload map[string]any) (map[string]any, error) {
	var res map[string]any
	err := c.do(http.MethodPost, "/compute/price", payload, &res)
	return res, err
}

func (c *Client) GetBars(symbol, timeframe string) ([]map[string]any, error) {
	var res []map[string]any
	q := url.Values{}
	q.Set("symbol", symbol)
	q.Set("timeframe", timeframe)
	err := c.do(http.MethodGet, "/data/bars?"+q.Encode(), nil, &res)
	return res, err
}

func (c *Client) OptimizePortfolio(payload map[string]any) (map[string]any, error) {
	var res map[string]any
	err := c.do(http.MethodPost, "/portfolio/optimize", payload, &res)
	return res, err
}

func (c *Client) GetJob(jobID string) (map[string]any, error) {
	var res map[string]any
	err := c.do(http.MethodGet, "/jobs/"+url.PathEscape(jobID), nil, &res)
	return res, err
}
