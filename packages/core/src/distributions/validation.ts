/**
 * Strict parameter name validation for distribution interfaces (D30).
 * Rejects unknown/misspelled parameter keys instead of silently ignoring them.
 */
export function assertKnownParams(
  distributionName: string,
  params: Record<string, unknown>,
  allowedKeys: readonly string[],
): void {
  const allowed = new Set(allowedKeys);
  const unknown = Object.keys(params).filter((k) => !allowed.has(k));
  if (unknown.length > 0) {
    throw new Error(
      `Distribution "${distributionName}" received unknown parameter(s): ${unknown.join(", ")}. Allowed parameters: ${allowedKeys.join(", ")}.`,
    );
  }
}
