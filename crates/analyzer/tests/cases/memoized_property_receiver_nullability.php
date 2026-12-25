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

final class CellHolder
{
    public null|Cell $cell = null;
}

function read_nullable_receiver_after_comparison(null|Cell $cell): string
{
    /** @mago-expect analysis:possibly-null-property-access */
    $size = $cell->size;
    if ($cell->size !== 3) {
        return (string) $size;
    }

    return $cell->grapheme;
}

function read_nullable_property_receiver_after_comparison(CellHolder $holder): string
{
    /** @mago-expect analysis:possibly-null-property-access */
    $size = $holder->cell->size;
    if ($holder->cell->size !== 3) {
        return (string) $size;
    }

    return $holder->cell->grapheme;
}
