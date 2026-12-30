<?php

declare(strict_types=1);

namespace PropertyWrittenBeforeThrow;

use RuntimeException;

final class Session
{
    public bool $closed = false;

    /** @mutation-free */
    public function isClosed(): bool
    {
        return $this->closed;
    }
}

/** @throws RuntimeException */
function risky(): void
{
    if (mt_rand(0, 1) === 1) { throw new RuntimeException('x'); }
}

function write_then_throw(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    try { if ($x) { $s->closed = true; throw new RuntimeException('a'); } risky(); } catch (RuntimeException) { if ($s->closed) { return 1; } }
    return 3;
}

function write_then_throw_method(Session $s, bool $x): int
{
    if ($s->isClosed()) { return 0; }
    try { if ($x) { $s->closed = true; throw new RuntimeException('a'); } risky(); } catch (RuntimeException) { if ($s->isClosed()) { return 1; } }
    return 3;
}

function write_then_call(Session $s): int
{
    if ($s->closed) { return 0; }
    try { $s->closed = true; risky(); $s->closed = false; } catch (RuntimeException) { if ($s->closed) { return 1; } }
    return 3;
}

function write_then_throw_after(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    try { if ($x) { $s->closed = true; throw new RuntimeException('a'); } risky(); } catch (RuntimeException) { echo 1; }
    if ($s->closed) { return 1; }
    return 3;
}

/** @throws RuntimeException */
function write_return_finally(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    try { if ($x) { $s->closed = true; return 4; } risky(); } finally { if ($s->closed) { echo 1; } }
    return 3;
}

function unchanged(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    try { if ($x) { throw new RuntimeException('a'); } risky(); } catch (RuntimeException) {
        // @mago-expect analysis:impossible-condition
        if ($s->closed) { return 1; }
    }
    return 3;
}

/** @throws RuntimeException */
function write_then_throw_finally(Session $s, bool $x): int
{
    if ($s->closed) { return 0; }
    try { if ($x) { $s->closed = true; throw new RuntimeException('a'); } risky(); } finally { if ($s->closed) { echo 1; } }
    return 3;
}

/** @throws RuntimeException */
function write_then_call_finally(Session $s): int
{
    if ($s->closed) { return 0; }
    try { $s->closed = true; risky(); $s->closed = false; } finally { if ($s->closed) { echo 1; } }
    return 3;
}

function unknown_before(Session $s): int
{
    try { $s->closed = true; risky(); $s->closed = false; } catch (RuntimeException) { if ($s->closed) { return 1; } }
    return 3;
}

/** @throws RuntimeException */
function unknown_before_finally(Session $s): int
{
    try { $s->closed = true; risky(); $s->closed = false; } finally { if ($s->closed) { echo 1; } }
    return 3;
}

final class Counter
{
    public static bool $on = false;
    public null|Session $session = null;
}

function static(bool $x): int
{
    if (Counter::$on) { return 0; }
    try { if ($x) { Counter::$on = true; throw new RuntimeException('a'); } risky(); } catch (RuntimeException) { if (Counter::$on) { return 1; } }
    return 3;
}

function static_call(): int
{
    if (Counter::$on) { return 0; }
    try { Counter::$on = true; risky(); Counter::$on = false; } catch (RuntimeException) { if (Counter::$on) { return 1; } }
    return 3;
}

function stays_not_null(Counter $c): Session
{
    if ($c->session === null) { return new Session(); }
    try { $c->session = new Session(); risky(); } catch (RuntimeException) { return $c->session; }
    return $c->session;
}

function stays_not_null_throw(Counter $c, bool $x): Session
{
    if ($c->session === null) { return new Session(); }
    try { if ($x) { $c->session = new Session(); throw new RuntimeException('a'); } } catch (RuntimeException) { return $c->session; }
    return $c->session;
}
