<?php

final class N
{
    public ?int $value = null;

    /** @psalm-assert-if-true int $value
     *  @psalm-assert-if-true int $other */
    public function next(?int $value, ?int $other): ?self
    {
        return $value !== null && $other !== null ? $this : null;
    }

    /** @psalm-assert-if-true int $other */
    public function only(?int $other): ?self
    {
        return $other !== null ? $this : null;
    }

    /** @psalm-assert-if-true int $value
     *  @psalm-assert-if-true int $other */
    public function ok(?int $value, ?int $other): bool
    {
        return $value !== null && $other !== null;
    }
}

function a(N $node, ?int $y): void
{
    if ($node = $node->next($node->value, $y)) {
        \Mago\confirm($y, 'int');
        \Mago\confirm($node->value, 'int|null');
    } else {
        \Mago\confirm($y, 'int|null');
    }
}

function b(N $node, ?int $y): void
{
    if ($node = $node->only($y)) {
        \Mago\confirm($y, 'int');
    } else {
        \Mago\confirm($y, 'null');
    }
}

function c(N $node, ?int $y): void
{
    if ($m = $node->next($node->value, $y)) {
        \Mago\confirm($y, 'int');
        \Mago\confirm($node->value, 'int');
    }
}

function d(N $node, ?int $y): void
{
    if (($node = $node->only($y)) !== null) {
        \Mago\confirm($y, 'int|null');
    }
}

function e(N $node, ?int $y): void
{
    $node = $node->ok($node->value, $y);
    if ($node) {
        \Mago\confirm($y, 'int');
    } else {
        \Mago\confirm($y, 'int|null');
    }
}

function g(N $node, ?int $y): void
{
    $node = $node->ok($y, $node->value);
    if ($node) {
        \Mago\confirm($y, 'int');
    }
}

function h(?string $x): void
{
    if ($ok = $ok = is_string($x)) {
        \Mago\confirm($x, 'string');
    } else {
        \Mago\confirm($x, 'null');
    }
}

function i(?string $x): void
{
    if ($a = $b = is_string($x)) {
        \Mago\confirm($x, 'string');
    }
}

function j(?string $x): void
{
    if ($a = $x = is_string($x)) {
        \Mago\confirm($x, 'true');
    }
}
