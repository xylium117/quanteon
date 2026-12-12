/**
 * Safe Mathematical Expression Parser and Evaluator
 *
 * Implements a recursive descent parser for mathematical expressions.
 * NEVER uses eval() or new Function().
 */

import type {
  ExpressionNode,
  BinaryOperator,
  UnaryOperator,
  EvaluationContext,
  ParsedExpression,
} from "../types";

export type TokenType =
  "NUMBER" | "IDENTIFIER" | "OPERATOR" | "LPAREN" | "RPAREN" | "COMMA" | "EOF";

export interface Token {
  type: TokenType;
  value: string;
  position: number;
}

export class ExpressionParseError extends Error {
  position: number;
  constructor(message: string, position: number = 0) {
    super(`Expression error at position ${position}: ${message}`);
    this.name = "ExpressionParseError";
    this.position = position;
  }
}

export class ExpressionEvaluationError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ExpressionEvaluationError";
  }
}

/**
 * Tokenizer
 */
export function tokenize(input: string): Token[] {
  const tokens: Token[] = [];
  let i = 0;

  while (i < input.length) {
    const char = input[i]!;

    // Whitespace
    if (/\s/.test(char)) {
      i++;
      continue;
    }

    // Number literals (integers, floats, scientific notation like 1.5e-3)
    if (
      /[0-9]/.test(char) ||
      (char === "." && i + 1 < input.length && /[0-9]/.test(input[i + 1]!))
    ) {
      const start = i;
      let hasDot = false;
      let hasExp = false;

      while (i < input.length) {
        const c = input[i]!;
        if (c === ".") {
          if (hasDot) break;
          hasDot = true;
          i++;
        } else if (c === "e" || c === "E") {
          if (hasExp) break;
          hasExp = true;
          i++;
          if (i < input.length && (input[i]! === "+" || input[i]! === "-")) {
            i++;
          }
        } else if (/[0-9]/.test(c)) {
          i++;
        } else {
          break;
        }
      }

      tokens.push({
        type: "NUMBER",
        value: input.slice(start, i),
        position: start,
      });
      continue;
    }

    // Identifiers (variable and function names)
    if (/[a-zA-Z_]/.test(char)) {
      const start = i;
      while (i < input.length && /[a-zA-Z0-9_]/.test(input[i]!)) {
        i++;
      }
      tokens.push({
        type: "IDENTIFIER",
        value: input.slice(start, i),
        position: start,
      });
      continue;
    }

    // Single character tokens
    if (char === "(") {
      tokens.push({ type: "LPAREN", value: "(", position: i });
      i++;
      continue;
    }
    if (char === ")") {
      tokens.push({ type: "RPAREN", value: ")", position: i });
      i++;
      continue;
    }
    if (char === ",") {
      tokens.push({ type: "COMMA", value: ",", position: i });
      i++;
      continue;
    }

    // Operators
    if ("+-*/^%".includes(char)) {
      tokens.push({ type: "OPERATOR", value: char, position: i });
      i++;
      continue;
    }

    throw new ExpressionParseError(`Unexpected character '${char}'`, i);
  }

  tokens.push({ type: "EOF", value: "", position: input.length });
  return tokens;
}

/**
 * Recursive Descent Parser
 * Grammar:
 * Expression    ::= Additive
 * Additive      ::= Multiplicative (('+' | '-') Multiplicative)*
 * Multiplicative::= Power (('*' | '/' | '%') Power)*
 * Power         ::= Unary ('^' Power)?   (Right-associative)
 * Unary         ::= ('+' | '-') Unary | Primary
 * Primary       ::= NUMBER | IDENTIFIER ('(' (Expression (',' Expression)*)? ')')? | '(' Expression ')'
 */
export class Parser {
  private tokens: Token[];
  private current: number = 0;

  constructor(tokens: Token[]) {
    this.tokens = tokens;
  }

  private peek(): Token {
    return this.tokens[this.current] || { type: "EOF", value: "", position: 0 };
  }

  private isAtEnd(): boolean {
    return this.peek().type === "EOF";
  }

  private advance(): Token {
    if (!this.isAtEnd()) this.current++;
    return this.tokens[this.current - 1]!;
  }

  private match(type: TokenType, value?: string): boolean {
    const token = this.peek();
    if (token.type !== type) return false;
    if (value !== undefined && token.value !== value) return false;
    this.advance();
    return true;
  }

  private consume(type: TokenType, message: string): Token {
    const token = this.peek();
    if (token.type === type) {
      return this.advance();
    }
    throw new ExpressionParseError(message, token.position);
  }

  public parse(): ExpressionNode {
    const node = this.parseExpression();
    if (!this.isAtEnd()) {
      const extra = this.peek();
      throw new ExpressionParseError(
        `Unexpected token '${extra.value}'`,
        extra.position,
      );
    }
    return node;
  }

  private parseExpression(): ExpressionNode {
    return this.parseAdditive();
  }

  private parseAdditive(): ExpressionNode {
    let left = this.parseMultiplicative();

    while (
      this.peek().type === "OPERATOR" &&
      (this.peek().value === "+" || this.peek().value === "-")
    ) {
      const opToken = this.advance();
      const right = this.parseMultiplicative();
      left = {
        type: "binary",
        operator: opToken.value as BinaryOperator,
        left,
        right,
      };
    }

    return left;
  }

  private parseMultiplicative(): ExpressionNode {
    let left = this.parsePower();

    while (
      this.peek().type === "OPERATOR" &&
      (this.peek().value === "*" ||
        this.peek().value === "/" ||
        this.peek().value === "%")
    ) {
      const opToken = this.advance();
      const right = this.parsePower();
      left = {
        type: "binary",
        operator: opToken.value as BinaryOperator,
        left,
        right,
      };
    }

    return left;
  }

  private parsePower(): ExpressionNode {
    const left = this.parseUnary();

    if (this.peek().type === "OPERATOR" && this.peek().value === "^") {
      this.advance(); // consume '^'
      const right = this.parsePower(); // Right-associative exponentiation
      return {
        type: "binary",
        operator: "^",
        left,
        right,
      };
    }

    return left;
  }

  private parseUnary(): ExpressionNode {
    if (
      this.peek().type === "OPERATOR" &&
      (this.peek().value === "+" || this.peek().value === "-")
    ) {
      const opToken = this.advance();
      const operand = this.parseUnary();
      return {
        type: "unary",
        operator: opToken.value as UnaryOperator,
        operand,
      };
    }

    return this.parsePrimary();
  }

  private parsePrimary(): ExpressionNode {
    const token = this.peek();

    // Number literal
    if (this.match("NUMBER")) {
      const val = parseFloat(token.value);
      if (isNaN(val)) {
        throw new ExpressionParseError(
          `Invalid numeric literal: ${token.value}`,
          token.position,
        );
      }
      return { type: "number", value: val };
    }

    // Identifier or function call
    if (this.match("IDENTIFIER")) {
      const name = token.value;

      // Function call
      if (this.match("LPAREN")) {
        const args: ExpressionNode[] = [];
        if (!this.match("RPAREN")) {
          do {
            args.push(this.parseExpression());
          } while (this.match("COMMA"));
          this.consume(
            "RPAREN",
            `Expected ')' after function arguments in ${name}()`,
          );
        }
        return {
          type: "function",
          name: name.toLowerCase(),
          args,
        };
      }

      // Variable or constant identifier
      return { type: "variable", name };
    }

    // Parenthesized expression
    if (this.match("LPAREN")) {
      const expr = this.parseExpression();
      this.consume("RPAREN", "Expected ')' to close parenthesized expression");
      return expr;
    }

    throw new ExpressionParseError(
      `Expected expression but found '${token.value || "end of input"}'`,
      token.position,
    );
  }
}

/**
 * Built-in Safe Math Functions
 */
export const BUILTIN_FUNCTIONS: Record<string, (...args: number[]) => number> =
  {
    sqrt: (x) => {
      if (x < 0)
        throw new ExpressionEvaluationError(
          "Cannot take square root of negative number",
        );
      return Math.sqrt(x);
    },
    abs: Math.abs,
    log: (x) => {
      if (x <= 0)
        throw new ExpressionEvaluationError(
          "Cannot take natural log of non-positive number",
        );
      return Math.log(x);
    },
    ln: (x) => {
      if (x <= 0)
        throw new ExpressionEvaluationError(
          "Cannot take natural log of non-positive number",
        );
      return Math.log(x);
    },
    log10: (x) => {
      if (x <= 0)
        throw new ExpressionEvaluationError(
          "Cannot take log10 of non-positive number",
        );
      return Math.log10(x);
    },
    log2: (x) => {
      if (x <= 0)
        throw new ExpressionEvaluationError(
          "Cannot take log2 of non-positive number",
        );
      return Math.log2(x);
    },
    exp: (x: number) => Math.exp(Math.max(-700, Math.min(700, x))),
    step: (x: number) => (x >= 0 ? 1 : 0),
    ifelse: (cond: number, a: number, b: number) => (cond > 0 ? a : b),
    sin: Math.sin,
    cos: Math.cos,
    tan: Math.tan,
    asin: (x) => {
      if (x < -1 || x > 1)
        throw new ExpressionEvaluationError(
          "asin argument out of range [-1, 1]",
        );
      return Math.asin(x);
    },
    acos: (x) => {
      if (x < -1 || x > 1)
        throw new ExpressionEvaluationError(
          "acos argument out of range [-1, 1]",
        );
      return Math.acos(x);
    },
    atan: Math.atan,
    min: (...args) => Math.min(...args),
    max: (...args) => Math.max(...args),
    pow: (b, e) => Math.pow(b, e),
    ceil: Math.ceil,
    floor: Math.floor,
    round: Math.round,
    sign: Math.sign,
  };

/**
 * Evaluates an AST Node given an evaluation context
 */
export function evaluateNode(
  node: ExpressionNode,
  context: EvaluationContext,
): number {
  switch (node.type) {
    case "number":
      return node.value;

    case "variable": {
      if (node.name in context.variables) {
        return context.variables[node.name]!;
      }
      if (context.randomVariables && node.name in context.randomVariables) {
        return context.randomVariables[node.name]!();
      }
      throw new ExpressionEvaluationError(`Undefined variable: '${node.name}'`);
    }

    case "unary": {
      const operand = evaluateNode(node.operand, context);
      if (node.operator === "-") return -operand;
      if (node.operator === "+") return operand;
      if (node.operator === "!") return operand === 0 ? 1 : 0;
      throw new ExpressionEvaluationError(
        `Unsupported unary operator: ${node.operator}`,
      );
    }

    case "binary": {
      const left = evaluateNode(node.left, context);
      const right = evaluateNode(node.right, context);

      switch (node.operator) {
        case "+":
          return left + right;
        case "-":
          return left - right;
        case "*":
          return left * right;
        case "/":
          if (right === 0) {
            throw new ExpressionEvaluationError("Division by zero");
          }
          return left / right;
        case "^":
          return Math.pow(left, right);
        case "%":
          if (right === 0) {
            throw new ExpressionEvaluationError("Modulo by zero");
          }
          return left % right;
        default:
          throw new ExpressionEvaluationError("Unsupported binary operator");
      }
    }

    case "function": {
      const fnName = node.name.toLowerCase();
      const fn = context.functions[fnName] || BUILTIN_FUNCTIONS[fnName];

      if (!fn) {
        throw new ExpressionEvaluationError(
          `Unknown function: '${node.name}()'`,
        );
      }

      const evaluatedArgs = node.args.map((arg) => evaluateNode(arg, context));
      const res = fn(...evaluatedArgs);

      if (isNaN(res) || !isFinite(res)) {
        throw new ExpressionEvaluationError(
          `Function '${fnName}' produced non-finite value: ${res}`,
        );
      }

      return res;
    }

    default:
      throw new ExpressionEvaluationError("Unknown AST node type");
  }
}

/**
 * Extracts all variable names referenced in an AST
 */
export function extractVariables(
  node: ExpressionNode,
  vars: Set<string> = new Set(),
): Set<string> {
  switch (node.type) {
    case "variable":
      vars.add(node.name);
      break;
    case "unary":
      extractVariables(node.operand, vars);
      break;
    case "binary":
      extractVariables(node.left, vars);
      extractVariables(node.right, vars);
      break;
    case "function":
      for (const arg of node.args) {
        extractVariables(arg, vars);
      }
      break;
  }
  return vars;
}

/**
 * Parses an expression string into AST and metadata
 */
export function parseExpression(formula: string): ParsedExpression {
  if (!formula || !formula.trim()) {
    throw new ExpressionParseError("Expression cannot be empty");
  }
  const tokens = tokenize(formula);
  const parser = new Parser(tokens);
  const ast = parser.parse();
  const variables = extractVariables(ast);

  return {
    ast,
    variables,
    constants: new Set(),
  };
}

/**
 * Topological sort and cycle detector for dependent expressions
 * e.g.:
 * Revenue = Price * Demand
 * Profit = Revenue - Cost
 */
export function solveExpressionOrder(
  expressions: Array<{ symbol: string; formula: string }>,
): {
  ordered: Array<{ symbol: string; formula: string; ast: ExpressionNode }>;
  errors: string[];
} {
  const errors: string[] = [];
  const symbolMap = new Map<
    string,
    { symbol: string; formula: string; ast: ExpressionNode; deps: Set<string> }
  >();

  // Parse all formulas
  for (const expr of expressions) {
    try {
      const parsed = parseExpression(expr.formula);
      symbolMap.set(expr.symbol, {
        symbol: expr.symbol,
        formula: expr.formula,
        ast: parsed.ast,
        deps: parsed.variables,
      });
    } catch (err: unknown) {
      errors.push(
        `Error in '${expr.symbol} = ${expr.formula}': ${(err as Error).message}`,
      );
    }
  }

  if (errors.length > 0) {
    return { ordered: [], errors };
  }

  // Topological sorting via DFS with cycle detection
  const visited = new Set<string>();
  const visiting = new Set<string>();
  const order: Array<{ symbol: string; formula: string; ast: ExpressionNode }> =
    [];

  function visit(symbol: string, path: string[]) {
    if (visiting.has(symbol)) {
      errors.push(
        `Circular dependency detected: ${[...path, symbol].join(" -> ")}`,
      );
      return;
    }
    if (visited.has(symbol)) return;

    visiting.add(symbol);
    path.push(symbol);

    const item = symbolMap.get(symbol);
    if (item) {
      for (const dep of item.deps) {
        if (symbolMap.has(dep)) {
          visit(dep, path);
        }
      }
    }

    visiting.delete(symbol);
    visited.add(symbol);
    path.pop();

    if (item) {
      order.push({ symbol: item.symbol, formula: item.formula, ast: item.ast });
    }
  }

  for (const symbol of symbolMap.keys()) {
    if (!visited.has(symbol)) {
      visit(symbol, []);
    }
  }

  return { ordered: order, errors };
}
