<?php

declare(strict_types=1);

/**
 * @param uppercase-string $s
 */
function takes_uppercase(string $s): void
{
    echo $s;
}

/**
 * @param lowercase-string $s
 */
function takes_lowercase(string $s): void
{
    echo $s;
}

/**
 * @param uppercase-string $upper
 * @param lowercase-string $lower
 */
function casing_with_a_letterless_literal(string $upper, string $lower, bool $flag): void
{
    takes_uppercase($flag ? $upper : '123');
    takes_lowercase($flag ? $lower : '4-5');
}
