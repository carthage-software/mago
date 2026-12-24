<?php

declare(strict_types=1);

final class Asserts
{
    /** @psalm-assert-if-true int $v */
    public function is(mixed $v): bool
    {
        return is_int($v);
    }

    /** @psalm-assert string $x */
    public function check(mixed $x): void
    {
        if (!is_string($x)) {
            exit(1);
        }
    }
}

final class AssertsToo
{
    /** @psalm-assert-if-true int $v */
    public function is(mixed $v): bool
    {
        return is_int($v);
    }
}

final class Silent
{
    public function is(mixed $v): bool
    {
        return true;
    }

    /** @return never */
    public function check(mixed $x): void
    {
        exit(1);
    }
}

function one_receiver_asserts(Asserts|Silent $o, int|string $v): void
{
    if ($o->is($v)) {
        if (is_string($v)) {
            echo 1;
        }
    }
}

function every_receiver_asserts(Asserts|AssertsToo $o, int|string $v): int
{
    if ($o->is($v)) {
        return $v;
    }

    return 0;
}

function other_receiver_never_returns(Asserts|Silent $o, mixed $x): string
{
    $o->check($x);

    return $x;
}

final class Foo
{
    /** @psalm-assert-if-true string $v */
    public function isString(mixed $v): bool
    {
        return is_string($v);
    }

    public function accepts(mixed $v): bool
    {
        return true;
    }

    /** @psalm-assert-if-true string $v */
    public static function staticIsString(mixed $v): bool
    {
        return is_string($v);
    }

    public static function staticAccepts(mixed $v): bool
    {
        return true;
    }
}

function method_name_union(int|string $v, bool $b): void
{
    $m = $b ? 'isString' : 'accepts';
    if ((new Foo())->$m($v)) {
        if (is_int($v)) {
            echo 1;
        }
    }
}

function static_method_name_union(int|string $v, bool $b): void
{
    $m = $b ? 'staticIsString' : 'staticAccepts';
    if (Foo::$m($v)) {
        if (is_int($v)) {
            echo 1;
        }
    }
}

function callable_array_union(int|string $v, bool $b): void
{
    $f = $b ? [new Foo(), 'isString'] : [new Foo(), 'accepts'];
    if ($f($v)) {
        if (is_int($v)) {
            echo 1;
        }
    }
}
