---
name: python-style
description: Use this skill when writing or editing Python code; it applies Black formatting and Google-style docstrings.
metadata:
  area: python
type: Skill
title: "python-style"
resource: /ai/shared/skills/python-style/SKILL.md
---

# Python style

Write Python that is ready for the project's formatter and documents its public interface. Follow existing project conventions and explicit user instructions when they differ.

## Quick start

```python
def greet(name: str) -> str:
    """Build a greeting for a person.

    Args:
        name: The person's name.

    Returns:
        The greeting.
    """
    return f"Hello, {name}!"
```

## Rules

- Format changed Python files with the project's configured Black command when available; Black reads its settings from `pyproject.toml`. Do not install a tool without project authorization.
- Give modules and public classes and functions useful docstrings. Describe behavior, constraints, and side effects rather than repeating the signature.
- Use Google-style sections when applicable: `Args:` for parameters, `Returns:` or `Yields:` for meaningful return values, and `Raises:` for exceptions callers need to handle. Document `*args` and `**kwargs` when their meaning is relevant.
- Follow the existing codebase for private helpers, overrides, tests, and inherited contracts; avoid adding redundant docstrings that obscure intent.
- Run the project's existing formatter and focused tests. If Black is unavailable or the project uses another formatter, report the validation gap instead of claiming formatting passed.

| Mistake | Why it fails | Do instead |
|---|---|---|
| Documenting only parameter types | It hides the reason and constraints for each value | Describe meaning, units, and accepted values |
| Listing exceptions that cannot reach callers | It creates a misleading API contract | Document observable exceptions |
| Reformatting unrelated files | It makes a small change harder to review | Format only the requested files |

## Before you hand over

| Question | If not | Action |
|---|---|---|
| Do public APIs explain their inputs and results? | A caller must infer the contract | Add concise Google-style sections where useful |
| Did the configured formatting and tests run? | Style or behavior remains unverified | Report what was unavailable and why |

## Boundary

**Owns:** Python source formatting and public docstring guidance.

**Does not own:** installing formatters, changing a project's established style, or replacing behavioral tests.
