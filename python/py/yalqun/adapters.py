"""Consume existing arrays only. Framework imports are optional."""
import ast

import numpy as np


def _ordered(data, order):
    a = np.asarray(data)
    if a.ndim != 1 or a.size < 2 or a.size & (a.size - 1):
        raise ValueError("Dimension")
    if a.dtype not in (np.complex64, np.complex128):
        raise ValueError("Type")
    if order == "lsb_first":
        n = a.size.bit_length() - 1
        a = a.reshape((2,) * n).transpose().reshape(-1)
    elif order != "msb_first":
        raise ValueError("BitOrder")
    return np.ascontiguousarray(a)


def from_qiskit(statevector):
    # q[0] already occupies the least significant bit.
    return _ordered(statevector.data, "msb_first")


def from_cirq(result, *, first_wire="lsb_first"):
    # First wire of the supplied tensor is normally the most significant.
    return _ordered(getattr(result, "final_state_vector", result), first_wire)


def from_pennylane(state, *, first_wire="lsb_first"):
    return _ordered(state, first_wire)


def _translate(source, condition):
    """Lower a restricted expression tree. Source is never executed."""
    tree = ast.parse(source)
    if len(tree.body) != 1 or not isinstance(tree.body[0], ast.FunctionDef):
        raise ValueError("Unsupported")
    f = tree.body[0]
    a = f.args
    if (f.decorator_list or a.defaults or a.kwonlyargs or a.posonlyargs or
            a.vararg or a.kwarg or getattr(f, "type_params", ()) or
            len(f.body) != 1 or not isinstance(f.body[0], ast.Return)):
        raise ValueError("Unsupported")
    types = {"probability", "i64", "f64", "bool"}
    args = {x.arg: x.annotation.id if isinstance(x.annotation, ast.Name) else ""
            for x in a.args}
    if (len(args) != len(a.args) or not f.name.isascii() or
            not all(k.isascii() and k not in {"true", "false"} and t in types
                    for k, t in args.items())):
        raise ValueError("Type")
    ret = (f.returns.id if isinstance(f.returns, ast.Name)
           else "bool" if condition and f.returns is None else "")
    if ret not in types or (condition and ret != "bool"):
        raise ValueError("Type")
    ops = {ast.GtE: ">=", ast.Gt: ">", ast.Lt: "<", ast.LtE: "<=", ast.Eq: "=="}

    def lower(node, depth=0):
        if depth > 32:
            raise ValueError("Overflow")
        if isinstance(node, ast.Name) and node.id in args:
            return node.id
        if isinstance(node, ast.Constant):
            if type(node.value) is bool:
                return str(node.value).lower()
            if type(node.value) is int:
                return str(node.value)
            if type(node.value) is float and np.isfinite(node.value):
                return np.format_float_positional(node.value, trim="0")
        if (isinstance(node, ast.UnaryOp) and isinstance(node.op, ast.USub)
                and isinstance(node.operand, ast.Constant)
                and type(node.operand.value) in (int, float)):
            return "-" + lower(node.operand, depth + 1)
        if isinstance(node, ast.BoolOp):
            joiner = " and " if isinstance(node.op, ast.And) else " or "
            return "(" + joiner.join(lower(x, depth + 1) for x in node.values) + ")"
        if isinstance(node, ast.Compare) and len(node.ops) == 1 and type(node.ops[0]) in ops:
            return (lower(node.left, depth + 1) + " " + ops[type(node.ops[0])] +
                    " " + lower(node.comparators[0], depth + 1))
        raise ValueError("Unsupported")

    params = ", ".join(f"{k}: {v}" for k, v in args.items())
    kind = "condition" if condition else "function"
    suffix = "" if condition else f" -> {ret}"
    return f"{kind} {f.name}({params}){suffix} => {lower(f.body[0].value)}\n"


def condition_source(source):
    return _translate(source, True)


def function_source(source):
    return _translate(source, False)
