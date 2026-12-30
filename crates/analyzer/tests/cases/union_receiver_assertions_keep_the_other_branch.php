<?php

final class A
{ /** @psalm-assert-if-true int $x */
    public function check(mixed $x): bool
    {
        return is_int($x);
    }

    /** @psalm-assert-if-true string $x
     *  @psalm-assert-if-true int $y */
    public function two(mixed $x, mixed $y): bool
    {
        return is_string($x) && is_int($y);
    }

    /** @psalm-assert-if-true !null $x */ public function set(mixed $x): bool
    {
        return $x !== null;
    }

    /** @psalm-assert-if-true int $x */ public function same(mixed $x): bool
    {
        return is_int($x);
    }

    /** @psalm-assert-if-false int $x */ public function not(mixed $x): bool
    {
        return !is_int($x);
    }
}

final class B
{ /** @psalm-assert-if-true string $x */
    public function check(mixed $x): bool
    {
        return is_string($x);
    }

    /** @psalm-assert-if-true string $x */ public function two(mixed $x, mixed $y): bool
    {
        return is_string($x);
    }

    /** @psalm-assert-if-true string $x */ public function set(mixed $x): bool
    {
        return is_string($x);
    }

    /** @psalm-assert-if-true int $x */ public function same(mixed $x): bool
    {
        return is_int($x);
    }

    /** @psalm-assert-if-false string $x */ public function not(mixed $x): bool
    {
        return !is_string($x);
    }
}

final class C
{ /** @psalm-assert-if-true float $x */
    public function check(mixed $x): bool
    {
        return is_float($x);
    }
}

function a(A|B $o, int|string|null $x): void
{
    if ($o->check($x)) {
        \Mago\confirm($x, 'int|string');
    } else {
        \Mago\confirm($x, 'int|null|string');
    }
}

function b(A|B|C $o, int|string|float|null $x): void
{
    if (!$o->check($x)) {
        \Mago\confirm($x, 'float|int|null|string');
    } else {
        \Mago\confirm($x, 'float|int|string');
    }
}

function c(A|B $o, int|string|null $x, ?int $y): void
{
    if ($o->two($x, $y)) {
        \Mago\confirm($x, 'string');
        \Mago\confirm($y, 'int|null');
    } else {
        \Mago\confirm($x, 'int|null|string');
        \Mago\confirm($y, 'int|null');
    }
}

function d(A|B $o, int|string|null $x): void
{
    if ($o->set($x)) {
        \Mago\confirm($x, 'int|string');
    } else {
        \Mago\confirm($x, 'int|null|string');
    }
}

function e(A|B $o, int|string|null $x): void
{
    if ($o->same($x)) {
        \Mago\confirm($x, 'int');
    } else {
        \Mago\confirm($x, 'null|string');
    }
}

function f(A|B $o, int|string|null $x): void
{
    if ($o->not($x)) {
        \Mago\confirm($x, 'int|null|string');
    } else {
        \Mago\confirm($x, 'int|string');
    }
}

function h(A|B $o, A|B $p, int|string|null $x): void
{
    if ($o->check($x) && $p->check($x)) {
        \Mago\confirm($x, 'int|string');
    }
    if (!$o->check($x)) {
        return;
    }
    \Mago\confirm($x, 'int|string');
}

function i(A|B $o, int|string|null $x): void
{
    $ok = $o->check($x);
    if ($ok) {
        \Mago\confirm($x, 'int|string');
    } else {
        \Mago\confirm($x, 'int|null|string');
    }
}
