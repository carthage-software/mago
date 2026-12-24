<?php

declare(strict_types=1);

/**
 * @assert falsy|int $value
 */
function int_or_falsy(mixed $value): void
{
}

/**
 * @return null|''|'0'
 */
function falsy_text(?string $text): ?string
{
    int_or_falsy($text);

    return $text;
}
