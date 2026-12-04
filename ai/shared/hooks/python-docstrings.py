"""Report common missing Google-style Python docstring sections."""
import ast
import re
import sys


def section_text(doc, heading):
    """Return a Google-style section's body, excluding later sections."""
    lines = doc.splitlines()
    for index, line in enumerate(lines):
        if line.strip() != f"{heading}:":
            continue
        indent = len(line) - len(line.lstrip())
        body = []
        for following in lines[index + 1:]:
            if following.strip() and len(following) - len(following.lstrip()) <= indent:
                break
            body.append(following)
        return "\n".join(body)
    return None


def function_body_nodes(node):
    """Walk a function body without attributing nested scopes to its parent."""
    pending = list(node.body)
    while pending:
        current = pending.pop()
        yield current
        if not isinstance(current, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Lambda)):
            pending.extend(ast.iter_child_nodes(current))


def inspect(path):
    """Collect findings for a Python source file."""
    try:
        with open(path, encoding="utf-8") as source:
            tree = ast.parse(source.read(), filename=path)
    except (OSError, UnicodeError, SyntaxError):
        return []
    findings = []
    if not ast.get_docstring(tree):
        findings.append(f"{path}:1: missing module docstring")
    for node in ast.walk(tree):
        if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) or node.name.startswith("_"):
            continue
        doc = ast.get_docstring(node)
        prefix = f"{path}:{node.lineno}: {node.name}"
        if not doc:
            findings.append(f"{prefix}: missing docstring")
            continue
        if isinstance(node, ast.ClassDef):
            continue
        args = [a.arg for a in (*node.args.posonlyargs, *node.args.args, *node.args.kwonlyargs) if a.arg not in ("self", "cls")]
        if node.args.vararg:
            args.append(node.args.vararg.arg)
        if node.args.kwarg:
            args.append(node.args.kwarg.arg)
        args_section = section_text(doc, "Args") or ""
        for arg in args:
            if not re.search(r"(?m)^\s*\*{0,2}" + re.escape(arg) + r"(?:\s*\([^\n]*\))?\s*:", args_section):
                findings.append(f"{prefix}: missing Args entry for {arg}")
        body = list(function_body_nodes(node))
        yields = any(isinstance(n, (ast.Yield, ast.YieldFrom)) for n in body)
        returns = any(isinstance(n, ast.Return) and n.value is not None for n in body)
        section = "Yields" if yields else "Returns" if returns else None
        if section and not re.search(r"(?m)^\s*" + section + r":\s*$", doc):
            findings.append(f"{prefix}: missing {section} section")
        if any(isinstance(n, ast.Raise) for n in body) and not re.search(r"(?m)^\s*Raises:\s*$", doc):
            findings.append(f"{prefix}: missing Raises section")
    return findings


if __name__ == "__main__":
    print("\n".join(item for path in sys.argv[1:] for item in inspect(path))[:4000])
