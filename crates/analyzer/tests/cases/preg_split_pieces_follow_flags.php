<?php

declare(strict_types=1);

/**
 * @param non-empty-string $subject
 *
 * @return list<non-empty-string>
 */
function preg_split_pieces_may_be_empty(string $subject): array
{
    $pieces = preg_split('/,/', $subject);
    if ($pieces === false) {
        return [];
    }

    // @mago-expect analysis:invalid-return-statement
    return $pieces;
}

/**
 * @param non-empty-string $piece
 */
function preg_split_takes_piece(string $piece): void
{
    echo $piece;
}

function preg_split_no_empty_pieces(string $subject): void
{
    $pieces = preg_split('/,/', $subject, -1, PREG_SPLIT_NO_EMPTY);
    if ($pieces === false) {
        return;
    }

    foreach ($pieces as $piece) {
        preg_split_takes_piece($piece);
    }
}

function preg_split_first_piece(string $subject): string
{
    $pieces = preg_split('/,/', $subject);

    return $pieces === false ? '' : $pieces[0];
}
