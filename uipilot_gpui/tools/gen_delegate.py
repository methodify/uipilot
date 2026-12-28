#!/usr/bin/env python3
"""Generate the delegating `Platform` and `PlatformWindow` impls.

GPUI's platform traits have about 200 methods. The agent wraps the real
platform and forwards every one of them, so this script writes the forwarding
code from the trait source. Run it again after every GPUI upgrade:

    python3 tools/gen_delegate.py <gpui>/src/platform.rs > src/platform/generated_pre.rs
    python3 tools/gen_delegate.py <gpui-fast>/src/platform.rs > src/platform/generated_fast.rs

Methods named in INTERCEPTED forward to a hand-written `agent_<name>` method in `src/platform.rs`.
"""
import re
import sys

INTERCEPTED = {
    "Platform": {"open_window"},
    "PlatformWindow": {
        "a11y_init",
        "a11y_tree_update",
        "on_request_frame",
        "on_input",
        "set_input_handler",
        "take_input_handler",
        "draw",
        "set_title",
        "get_title",
    },
}


# `as_test` returns a crate-private type, so it can't be forwarded.
SKIPPED = {"as_test"}


def trait_body(src, name):
    start = re.search(r"pub trait %s\b[^{]*\{" % name, src)
    i = start.end()
    depth = 1
    while depth:
        c = src[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        i += 1
    return src[start.end() : i - 1]


def strip_comments(body):
    return re.sub(r"//[^\n]*", "", body)


def methods(body):
    """Yield (attrs, signature) for each method in a trait body."""
    body = strip_comments(body)
    i = 0
    n = len(body)
    attrs = []
    while i < n:
        if body[i].isspace():
            i += 1
            continue
        if body.startswith("#[", i):
            depth = 0
            j = i + 1
            while True:
                if body[j] == "[":
                    depth += 1
                elif body[j] == "]":
                    depth -= 1
                    if depth == 0:
                        break
                j += 1
            attrs.append(body[i : j + 1])
            i = j + 1
            continue
        if body.startswith("fn ", i) or body.startswith("unsafe fn ", i):
            # the signature ends at the first `;` or `{` outside (), <>, []
            j = i
            depth = 0
            while True:
                c = body[j]
                if c in "([":
                    depth += 1
                elif c in ")]":
                    depth -= 1
                elif depth == 0 and c in ";{":
                    break
                j += 1
            sig = " ".join(body[i:j].split())
            if body[j] == "{":
                depth = 1
                j += 1
                while depth:
                    if body[j] == "{":
                        depth += 1
                    elif body[j] == "}":
                        depth -= 1
                    j += 1
            else:
                j += 1
            yield attrs, sig
            attrs = []
            i = j
            continue
        raise SystemExit("unexpected trait item at: %r" % body[i : i + 60])


def split_args(arglist):
    out, depth, cur = [], 0, ""
    for c in arglist:
        if c in "(<[":
            depth += 1
        elif c in ")>]":
            depth -= 1
        if c == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += c
    if cur.strip():
        out.append(cur)
    return [a.strip() for a in out]


def arg_names(sig):
    start = sig.index("(")
    depth = 0
    for j in range(start, len(sig)):
        if sig[j] == "(":
            depth += 1
        elif sig[j] == ")":
            depth -= 1
            if depth == 0:
                break
    names = []
    for a in split_args(sig[start + 1 : j]):
        if a in ("&self", "&mut self", "self"):
            continue
        names.append(a.split(":")[0].strip().lstrip("_") or "_")
    return names


def fix_sig(sig):
    """Rename `_arg` parameters to `arg` so the body can forward them."""
    sig = re.sub(r"([(,]\s*)_([a-z])", r"\1\2", sig)
    # gpui-fast names fork-only types by module path; they are re-exported at the crate root.
    sig = re.sub(r"crate::fast::(?:\w+::)*", "gpui::", sig)
    return sig.replace("crate::", "gpui::")


def emit(src, trait, target, inner):
    print("impl %s for %s {" % (trait, target))
    for attrs, sig in methods(trait_body(src, trait)):
        name = re.match(r"(?:unsafe )?fn (\w+)", sig).group(1)
        is_unsafe = sig.startswith("unsafe ")
        if name in SKIPPED:
            continue
        for a in attrs:
            if a.startswith("#[cfg"):
                # `test` there means gpui's own test build; this crate mirrors the features.
                a = a.replace("any(test, ", "any(")
                # A one-item `any(..)` is what is left of `any(test, X)`.
                a = re.sub(r"#\[cfg\(any\(([^,()]+)\)\)\]", r"#[cfg(\1)]", a)
                print("    " + a)
        print("    %s {" % fix_sig(sig))
        if name in INTERCEPTED[trait]:
            # the hand-written inherent method in src/platform.rs
            call = "self.agent_%s(%s)" % (name, ", ".join(arg_names(sig)))
        else:
            call = "%s.%s(%s)" % (inner, name, ", ".join(arg_names(sig)))
        if is_unsafe:
            call = "unsafe { %s }" % call
        print("        " + call)
        print("    }")
    print("}")
    print()


def main():
    src = open(sys.argv[1]).read()
    print("// @generated by tools/gen_delegate.py from gpui's src/platform.rs. Do not edit.")
    print("#![allow(clippy::too_many_arguments, deprecated)]")
    print()
    print("use super::*;")
    print("use crate::g as gpui;")
    print()
    emit(src, "Platform", "AgentPlatform", "self.inner")
    emit(src, "PlatformWindow", "AgentWindow", "self.inner")


main()
