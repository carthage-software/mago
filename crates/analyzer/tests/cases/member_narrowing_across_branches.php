<?php

declare(strict_types=1);

namespace MemberNarrowingAcrossBranches;

use RuntimeException;

final class Session
{
    public bool $closed = false;

    /** @throws RuntimeException */
    public function exchange(): int
    {
        $this->closed = true;

        throw new RuntimeException('closed');
    }

    public function close(): bool
    {
        $this->closed = true;

        return true;
    }
}

function through_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x) { $s->close(); }
    return $s->closed ? 1 : 2;
}

function through_else(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x) { echo 1; } else { $s->close(); }
    return $s->closed ? 1 : 2;
}

function through_elseif(Session $s, int $x): int
{
    if ($s->closed) { return 0; }
    if ($x === 1) { echo 1; } elseif ($x === 2) { $s->close(); }
    return $s->closed ? 1 : 2;
}

function through_ternary(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ? $s->close() : false;
    return $s->closed ? 1 : 2;
}

function through_ternary_else(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ? false : $s->close();
    return $s->closed ? 1 : 2;
}

function through_and(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x && $s->close();
    return $s->closed ? 1 : 2;
}

function through_or(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x || $s->close();
    return $s->closed ? 1 : 2;
}

function through_coalesce(Session $s, ?bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ?? $s->close();
    return $s->closed ? 1 : 2;
}

function through_coalesce_assign(Session $s, ?bool $x): int
{
    if ($s->closed) { return 0; }
    $x ??= $s->close();
    return $s->closed ? 1 : 2;
}

/** @param list<int> $xs */
function through_foreach_after(Session $s, array $xs): int
{
    if ($s->closed) { return 0; }
    foreach ($xs as $x) { $s->close(); }
    return $s->closed ? 1 : 2;
}

function through_while_after(Session $s, int $n): int
{
    if ($s->closed) { return 0; }
    while ($n > 0) { $s->close(); $n--; }
    return $s->closed ? 1 : 2;
}

function through_for_after(Session $s, int $n): int
{
    if ($s->closed) { return 0; }
    for ($i = 0; $i < $n; $i++) { $s->close(); }
    return $s->closed ? 1 : 2;
}

function through_do_after(Session $s, int $n): int
{
    if ($s->closed) { return 0; }
    do { $s->close(); $n--; } while ($n > 0);
    return $s->closed ? 1 : 2;
}

/** @param list<int> $xs */
function through_foreach_next_turn(Session $s, array $xs): int
{
    if ($s->closed) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->closed) { $c++; } $s->close(); }
    return $c;
}

/** @param list<int> $xs */
function through_foreach_next_turn_continue(Session $s, array $xs): int
{
    if ($s->closed) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->closed) { $c++; } if ($x === 1) { $s->close(); continue; } $c += 2; }
    return $c;
}

function through_for_continue_same_object(Session $s, int $n): int
{
    $c = 0;
    for ($i = 0; $i < $n; $i++) { if ($s->closed) { continue; } $c++; }
    return $c;
}

/** @param list<Session> $xs */
function through_foreach_target(array $xs): int
{
    $c = 0;
    foreach ($xs as $s) { if ($s->closed) { continue; } $c++; }
    return $c;
}

/** @param list<Session> $xs */
function through_foreach_no_continue(array $xs): int
{
    $c = 0;
    foreach ($xs as $s) { if ($s->closed) { return $c; } $c++; }
    return $c;
}

function through_condition_or(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x || $s->close()) { return $s->closed ? 1 : 2; }
    return 3;
}

function through_ternary_condition_else(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    return ($x && $s->close()) ? 5 : ($s->closed ? 1 : 2);
}

function through_and_body(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x && $s->close()) { return $s->closed ? 1 : 2; }
    return 3;
}

function through_and_body_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x && $s->close()) { if ($s->closed) { return 1; } }
    return 3;
}

function through_or_body_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x || $s->close()) { if ($s->closed) { return 1; } }
    return 3;
}

function through_or_else_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x || !$s->close()) { return 2; } elseif ($s->closed) { return 1; }
    return 3;
}

function through_and_else(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x && !$s->close()) { return 2; } else { if ($s->closed) { return 1; } }
    return 3;
}

function through_for_post(Session $s, int $n): int
{
    if ($s->closed) { return 0; }
    $c = 0;
    for ($i = 0; $i < $n; $s->close()) { if ($s->closed) { $c++; } $i++; }
    return $c;
}

function through_while_condition(Session $s): int
{
    if ($s->closed) { return 0; }
    $c = 0;
    while ($s->close()) { if ($s->closed) { $c++; return $c; } }
    return $c;
}

/** @param list<Session> $xs */
function through_foreach_while_inner(array $xs, int $n): int
{
    $c = 0;
    foreach ($xs as $s) { while ($n > 0) { if ($s->closed) { continue 2; } $n--; } $c++; }
    return $c;
}

/** @param list<int> $xs */
function through_nested_continue_two(Session $s, array $xs): int
{
    if ($s->closed) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->closed) { $c++; } foreach ($xs as $y) { if ($y === $x) { $s->close(); continue 2; } } $c += 2; }
    return $c;
}

function through_do_while_condition(Session $s): int
{
    if ($s->closed) { return 0; }
    do { $s->close(); } while (!$s->closed);
    return 3;
}

function through_ternary_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ? $s->close() : false;
    if ($s->closed) { return 1; }
    return 3;
}

function through_reassign_if(Session $s, Session $t, bool $x): int
{
    if ($s->closed) { return 0; }
    if ($x) { $s = $t; }
    if ($s->closed) { return 1; }
    return 3;
}

function through_reassign_ternary(Session $s, Session $t, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ? ($s = $t) : 1;
    if ($s->closed) { return 1; }
    return 3;
}

/** @param list<Session> $ts */
function through_reassign_loop(Session $s, array $ts): int
{
    if ($s->closed) { return 0; }
    foreach ($ts as $t) { $s = $t; }
    if ($s->closed) { return 1; }
    return 3;
}

function through_coalesce_if(Session $s, ?bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ?? $s->close();
    if ($s->closed) { return 1; }
    return 3;
}

function through_elvis_if(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    $y = $x ?: $s->close();
    if ($s->closed) { return 1; }
    return 3;
}

function through_elseif_condition(Session $s, int $x): int
{
    if ($s->closed) { return 0; }
    if ($x === 1) { echo 1; } elseif ($s->close()) { echo 2; }
    if ($s->closed) { return 1; }
    return 3;
}

function through_or_both(Session $s): int
{
    if ($s->closed || $s->close()) { return 0; }
    if ($s->closed) { return 1; }
    return 3;
}

function through_and_both(Session $s): int
{
    if (!$s->closed && $s->close()) { if ($s->closed) { return 1; } }
    return 3;
}
