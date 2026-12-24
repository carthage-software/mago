<?php

declare(strict_types=1);

function short_ternary_narrows_like_or_consume(string|int $value): void
{
    echo $value;
}

function short_ternary_narrows_like_or(string|int|null $value): void
{
    if (is_string($value) ?: is_int($value)) {
        short_ternary_narrows_like_or_consume($value);
    }
}

function negated_short_ternary_narrows_like_negated_or(string|int|null $value): null
{
    if (!(is_string($value) ?: is_int($value))) {
        return $value;
    }

    return null;
}
