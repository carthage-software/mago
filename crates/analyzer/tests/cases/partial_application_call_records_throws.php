<?php

/** @throws RuntimeException */
function risky(string $value, int $count): string
{
    if ($count > 1) {
        throw new RuntimeException($value);
    }

    return $value;
}

function calls_partial(string $value): string
{
    $risky = risky(?, 1);

    return $risky($value); // @mago-expect analysis:unhandled-thrown-type
}

/** @return (Closure(string): string) */
function returns_partial(): Closure
{
    return risky(?, 1);
}
