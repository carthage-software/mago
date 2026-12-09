<?php

declare(strict_types=1);

function suffix(string $glob, int $index): string
{
    $suffix = '';
    if (!isset($glob[$index]) || '/' === $glob[$index]) {
        if (!isset($glob[$index])) {
            $suffix .= '?';
        }
    }

    return $suffix;
}

function character_or_default(string $value, int $index): string
{
    if (!isset($value[$index])) {
        return 'X';
    }

    return $value[$index];
}
