<?php

declare(strict_types=1);

final class Cell
{
    public int $size = 0;

    public string $grapheme = '';
}

function read_after_comparison(null|Cell $cell): string
{
    if ($cell === null) {
        return '';
    }

    $size = $cell->size;
    if ($cell->size !== 3) {
        return (string) $size;
    }

    return $cell->grapheme;
}

function nullsafe_read_after_comparison(null|Cell $cell): string
{
    $size = $cell?->size;
    if ($cell?->size !== 3) {
        return (string) $size;
    }

    return $cell->grapheme;
}
