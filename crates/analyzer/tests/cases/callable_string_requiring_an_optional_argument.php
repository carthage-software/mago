<?php

declare(strict_types=1);

/** @param callable(int=): string $f */
function with_optional(callable $f): string
{
    return $f();
}

/** @param callable(int): string $f */
function with_required(callable $f): string
{
    return $f(1);
}

final class C
{
    public static function one(int $_a): string
    {
        return 'a';
    }
}

function one(int $_a): string
{
    return 'a';
}

// @mago-expect analysis:possibly-invalid-argument
with_optional('one');
// @mago-expect analysis:possibly-invalid-argument
with_optional([C::class, 'one']);

with_required('one');
with_required([C::class, 'one']);
