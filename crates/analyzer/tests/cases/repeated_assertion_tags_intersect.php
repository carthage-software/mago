<?php

class P {}

class K extends P {}

/** @template T of object */
final class M
{
    /** @psalm-assert-if-true positive-int $x
     *  @psalm-assert-if-true int $x */
    public function ab(mixed $x): bool
    {
        return is_int($x) && $x > 0;
    }

    /** @psalm-assert-if-true int $x
     *  @psalm-assert-if-true positive-int $x */
    public function ba(mixed $x): bool
    {
        return is_int($x) && $x > 0;
    }

    /** @psalm-assert-if-true Countable $x
     *  @psalm-assert-if-true Traversable $x */
    public function ct(mixed $x): bool
    {
        return $x instanceof Countable && $x instanceof Traversable;
    }

    /** @psalm-assert-if-true P $x
     *  @phpstan-assert-if-true K $x */
    public function pk(mixed $x): bool
    {
        return $x instanceof K;
    }

    /** @psalm-assert-if-true K $x
     *  @phpstan-assert-if-true K $x */
    public function kk(mixed $x): bool
    {
        return $x instanceof K;
    }

    /** @psalm-assert-if-true int|string $x
     *  @psalm-assert-if-true positive-int|non-empty-string $x */
    public function un(mixed $x): bool
    {
        return $x === 1;
    }

    /** @psalm-assert-if-true string|null $x
     *  @psalm-assert-if-true !null $x */
    public function mix(mixed $x): bool
    {
        return is_string($x);
    }

    /** @psalm-assert-if-true array $x
     *  @psalm-assert-if-true iterable<int, string> $x */
    public function arr(mixed $x): bool
    {
        return is_array($x);
    }

    /** @psalm-assert-if-false positive-int $x
     *  @psalm-assert-if-false int $x */
    public function neg(mixed $x): bool
    {
        return !is_int($x) || $x < 1;
    }

    /** @psalm-assert positive-int $x
     *  @psalm-assert int $x */
    public function must(mixed $x): void
    {
        if (!is_int($x) || $x < 1)
            exit(1);
    }

    /** @psalm-assert-if-true T $x
     *  @psalm-assert-if-true Countable $x */
    public function tpl(mixed $x): bool
    {
        return $x instanceof Countable;
    }
}

final class A2
{ /** @psalm-assert-if-true positive-int $x
 *  @psalm-assert-if-true int $x */
    public function c(mixed $x): bool
    {
        return is_int($x) && $x > 0;
    }
}

final class B2
{ /** @psalm-assert-if-true non-empty-string $x
 *  @psalm-assert-if-true string $x */
    public function c(mixed $x): bool
    {
        return is_string($x) && $x !== '';
    }
}

function a(M $m, ?int $x): void
{
    if ($m->ab($x)) {
        \Mago\confirm($x, 'positive-int');
    } else {
        \Mago\confirm($x, 'non-positive-int|null');
    }
}

function b(M $m, ?int $x): void
{
    if ($m->ba($x)) {
        \Mago\confirm($x, 'positive-int');
    } else {
        \Mago\confirm($x, 'non-positive-int|null');
    }
}

function c(M $m, object $x): void
{
    if ($m->ct($x)) {
        \Mago\confirm($x, 'Countable&Traversable<mixed, mixed>');
    }
}

function d(M $m, object $x): void
{
    if ($m->pk($x)) {
        \Mago\confirm($x, 'P&K');
    }
}

function e(M $m, object $x): void
{
    if ($m->kk($x)) {
        \Mago\confirm($x, 'K');
    }
}

function f(M $m, mixed $x): void
{
    if ($m->un($x)) {
        \Mago\confirm($x, 'non-empty-string|positive-int');
    }
}

function g(M $m, int|string|null $x): void
{
    if ($m->mix($x)) {
        \Mago\confirm($x, 'string');
    }
}

function h(M $m, mixed $x): void
{
    if ($m->arr($x)) {
        foreach ($x as $k => $v) {
            \Mago\confirm($k, 'int');
            \Mago\confirm($v, 'string');
        }
        echo count($x);
    }
}

function i(M $m, ?int $x): void
{
    if ($m->neg($x)) {
        \Mago\confirm($x, 'non-positive-int|null');
    } else {
        \Mago\confirm($x, 'positive-int');
    }
}

function j(M $m, ?int $x): void
{
    $m->must($x);
    \Mago\confirm($x, 'positive-int');
}

/** @param M<P> $m */
function k(M $m, object $x): void
{
    if ($m->tpl($x)) {
        \Mago\confirm($x, 'P&Countable');
    }
}

function l(A2|B2 $o, int|string|null $x): void
{
    if ($o->c($x)) {
        \Mago\confirm($x, 'non-empty-string|positive-int');
    } else {
        \Mago\confirm($x, 'int|null|string');
    }
}

function m(M $m, ?int $x): void
{
    if ($ok = $m->ab($x)) {
        \Mago\confirm($x, 'positive-int');
    }
}
