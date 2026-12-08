<?php

declare(strict_types=1);

function int_or_string(int|string|bool $value): int|string
{
    if (is_int($value) xor is_string($value)) {
        return $value;
    }

    return 1;
}

function both_or_none(?string $text, ?int $number): int
{
    if ($text === null xor $number === null) {
        return 0;
    }

    if ($text === null) {
        return 1;
    }

    return strlen($text) + $number;
}

function assigned_in_xor(bool $flag, ?string $source): string
{
    if ($flag xor ($copy = $source) !== null) {
        return 'odd';
    }

    return $copy ?? 'none';
}
