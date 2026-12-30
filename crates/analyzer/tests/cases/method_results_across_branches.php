<?php

declare(strict_types=1);

namespace MethodResultsAcrossBranches;

use LogicException;
use RuntimeException;

final class Session
{
    private bool $closed = false;

    /** @mutation-free */
    public function isClosed(): bool
    {
        return $this->closed;
    }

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
    if ($s->isClosed()) { return 0; }
    if ($x) { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_else(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x) { echo 1; } else { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_elseif(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x === 1) { echo 1; } elseif ($x === 2) { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_switch(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch ($x) { case 1: echo 1; break; case 2: $s->close(); break; default: echo 3; }
    return $s->isClosed() ? 1 : 2;
}

function through_match(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = match ($x) { 1 => true, 2 => $s->close(), default => false };
    return $s->isClosed() ? 1 : 2;
}

function through_ternary(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ? $s->close() : false;
    return $s->isClosed() ? 1 : 2;
}

function through_ternary_else(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ? false : $s->close();
    return $s->isClosed() ? 1 : 2;
}

function through_and(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x && $s->close();
    return $s->isClosed() ? 1 : 2;
}

function through_or(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x || $s->close();
    return $s->isClosed() ? 1 : 2;
}

function through_coalesce(Session $s, ?bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ?? $s->close();
    return $s->isClosed() ? 1 : 2;
}

function through_coalesce_assign(Session $s, ?bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $x ??= $s->close();
    return $s->isClosed() ? 1 : 2;
}

/** @param list<int> $xs */
function through_foreach_after(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($xs as $x) { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_while_after(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    while ($n > 0) { $s->close(); $n--; }
    return $s->isClosed() ? 1 : 2;
}

function through_for_after(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    for ($i = 0; $i < $n; $i++) { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_do_after(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    do { $s->close(); $n--; } while ($n > 0);
    return $s->isClosed() ? 1 : 2;
}

/** @param list<int> $xs */
function through_foreach_next_turn(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->isClosed()) { $c++; } $s->close(); }
    return $c;
}

/** @param list<int> $xs */
function through_foreach_next_turn_continue(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->isClosed()) { $c++; } if ($x === 1) { $s->close(); continue; } $c += 2; }
    return $c;
}

function through_for_continue_same_object(Session $s, int $n): int
{
    $c = 0;
    for ($i = 0; $i < $n; $i++) { if ($s->isClosed()) { continue; } $c++; }
    return $c;
}

/** @param list<int> $xs */
function through_foreach_after_break(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($xs as $x) { if ($x === 1) { $s->close(); break; } }
    return $s->isClosed() ? 1 : 2;
}

/** @param list<Session> $xs */
function through_foreach_target(array $xs): int
{
    $c = 0;
    foreach ($xs as $s) { if ($s->isClosed()) { continue; } $c++; }
    return $c;
}

/** @param list<Session> $xs */
function through_foreach_no_continue(array $xs): int
{
    $c = 0;
    foreach ($xs as $s) { if ($s->isClosed()) { return $c; } $c++; }
    return $c;
}

function through_try_after(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { $s->exchange(); } catch (RuntimeException) { echo 1; }
    return $s->isClosed() ? 1 : 2;
}

function through_catch_call_after(Session $s, callable $f): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } catch (RuntimeException) { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

/** @throws RuntimeException */
function through_finally(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    try { $s->exchange(); } finally { if ($s->isClosed()) { $c++; echo $c; } }
    return $c;
}

function through_finally_after_catch(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } catch (RuntimeException) { $s->close(); } finally { if ($s->isClosed()) { echo 2; } }
    return 1;
}

function through_after_finally(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } finally { $s->close(); }
    return $s->isClosed() ? 1 : 2;
}

function through_try_reassigned(Session $s, Session $t): int
{
    if ($s->isClosed()) { return 0; }
    try { $s = $t; $t->exchange(); } catch (RuntimeException) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_try_leaving_branch(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { $s->close(); throw new RuntimeException('x'); } } catch (RuntimeException) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_condition_or(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x || $s->close()) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_ternary_condition_else(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    return ($x && $s->close()) ? 5 : ($s->isClosed() ? 1 : 2);
}

function through_and_body(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x && $s->close()) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_and_body_if(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x && $s->close()) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_or_body_if(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x || $s->close()) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_or_else_if(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x || !$s->close()) { return 2; } elseif ($s->isClosed()) { return 1; }
    return 3;
}

function through_and_else(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x && !$s->close()) { return 2; } else { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_switch_if(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch ($x) { case 1: $s->close(); break; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_switch_fallthrough(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch ($x) { case 1: $s->close(); case 2: if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_match_cond(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    return match (true) { $x === 1 && $s->close() => 1, $s->isClosed() => 4, default => 5 };
}

function through_while_break(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    while ($n > 0) { $n--; if ($n === 3) { $s->close(); break; } }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_while_true_break(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    while (true) { $n--; if ($n === 3) { $s->close(); break; } }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_finally_if(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } finally { $s->close(); }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_catch_if(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { $s->exchange(); } catch (RuntimeException) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_after_try_if(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } catch (RuntimeException) { $s->close(); }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_for_post(Session $s, int $n): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    for ($i = 0; $i < $n; $s->close()) { if ($s->isClosed()) { $c++; } $i++; }
    return $c;
}

function through_while_condition(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    while ($s->close()) { if ($s->isClosed()) { $c++; return $c; } }
    return $c;
}

/** @param list<Session> $xs */
function through_foreach_while_inner(array $xs, int $n): int
{
    $c = 0;
    foreach ($xs as $s) { while ($n > 0) { if ($s->isClosed()) { continue 2; } $n--; } $c++; }
    return $c;
}

/** @param list<int> $xs */
function through_nested_continue_two(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    $c = 0;
    foreach ($xs as $x) { if ($s->isClosed()) { $c++; } foreach ($xs as $y) { if ($y === $x) { $s->close(); continue 2; } } $c += 2; }
    return $c;
}

/** @param list<int> $xs */
function through_nested_break_two(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($xs as $x) { foreach ($xs as $y) { if ($y === $x) { $s->close(); break 2; } } }
    return $s->isClosed() ? 1 : 2;
}

/** @param list<int> $xs */
function through_try_break_finally(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($xs as $x) { try { if ($x === 1) { $s->close(); break; } } finally { echo 1; } }
    return $s->isClosed() ? 1 : 2;
}

/** @param list<int> $xs */
function through_break_in_switch(Session $s, array $xs): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($xs as $x) { switch ($x) { case 1: $s->close(); break 2; default: echo 1; } }
    return $s->isClosed() ? 1 : 2;
}

function through_nested_try_throw(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { try { if ($x) { $s->close(); throw new LogicException('x'); } } catch (RuntimeException) { return 9; } } catch (LogicException) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_return_then_finally(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { $s->close(); return 4; } } finally { if ($s->isClosed()) { echo 1; } }
    return 3;
}

function through_do_while_condition(Session $s): int
{
    if ($s->isClosed()) { return 0; }
    do { $s->close(); } while (!$s->isClosed());
    return 3;
}

function through_call_in_leaving_branch(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { return $s->exchange(); } } catch (RuntimeException) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_match_arm_leaves(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    try { match ($x) { 1 => $s->exchange(), default => 0 }; } catch (RuntimeException) { return $s->isClosed() ? 1 : 2; }
    return 3;
}

function through_ternary_if(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ? $s->close() : false;
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_match_if(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = match ($x) { 1 => true, 2 => $s->close(), default => false };
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_reassign_if(Session $s, Session $t, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x) { $s = $t; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_reassign_switch(Session $s, Session $t, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch ($x) { case 1: $s = $t; break; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_reassign_match(Session $s, Session $t, int $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = match ($x) { 1 => $s = $t, default => 1 };
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_reassign_ternary(Session $s, Session $t, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ? ($s = $t) : 1;
    if ($s->isClosed()) { return 1; }
    return 3;
}

/** @param list<Session> $ts */
function through_reassign_loop(Session $s, array $ts): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($ts as $t) { $s = $t; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

/** @param list<Session> $ts */
function through_reassign_break(Session $s, array $ts): int
{
    if ($s->isClosed()) { return 0; }
    foreach ($ts as $t) { if ($t !== $s) { $s = $t; break; } }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_reassign_throw(Session $s, Session $t, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { $s = $t; throw new LogicException('x'); } } catch (LogicException) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_reassign_finally(Session $s, Session $t): int
{
    if ($s->isClosed()) { return 0; }
    try { echo 1; } finally { $s = $t; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_finally_after_return_branch(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { $s->close(); return 5; } } finally { $s->close(); }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_nested_finally(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { try { echo 1; } finally { if ($x) { $s->close(); throw new LogicException('x'); } } } catch (LogicException) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_throw_in_catch(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { try { if ($x) { throw new RuntimeException('x'); } } catch (RuntimeException) { $s->close(); throw new LogicException('x'); } } catch (LogicException) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_coalesce_if(Session $s, ?bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ?? $s->close();
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_elvis_if(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = $x ?: $s->close();
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_match_condition(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    $y = match (true) { $x === 1, $s->close() => 1, default => 2 };
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_switch_condition(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch (true) { case $x === 1: echo 1; break; case $s->close(): echo 2; break; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_elseif_condition(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    if ($x === 1) { echo 1; } elseif ($s->close()) { echo 2; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_or_both(Session $s): int
{
    if ($s->isClosed() || $s->close()) { return 0; }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_switch_condition_body(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch (true) { case $x === 1: echo 1; break; case $s->close(): if ($s->isClosed()) { return 1; } break; }
    return 3;
}

function through_switch_later_case(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch (true) { case $x === 1: echo 1; break; case $s->close(): break; default: if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_switch_condition_first(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    switch ($x) { case $s->close() ? 1 : 2: if ($s->isClosed()) { return 1; } }
    if ($s->isClosed()) { return 1; }
    return 3;
}

function through_and_both(Session $s): int
{
    if (!$s->isClosed() && $s->close()) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function through_match_later_condition(Session $s, int $x): int
{
    if ($s->isClosed()) { return 0; }
    return match (true) { $x === 1 => 1, $s->close() => $s->isClosed() ? 6 : 7, $s->isClosed() => 4, default => 5 };
}
