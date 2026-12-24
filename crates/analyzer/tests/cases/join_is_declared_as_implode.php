<?php

declare(strict_types=1);

/** @param non-empty-string $s */
function join_takes_non_empty(string $s): void
{
    echo $s;
}

/** @param list<string> $words */
function join_without_separator(array $words): string
{
    // @mago-expect analysis:too-few-arguments
    return join(array: $words);
}

function join_of_one_empty_piece_is_empty(): bool
{
    return join(',', ['']) === '';
}

function join_separator_between_pieces(string $a, string $b): void
{
    join_takes_non_empty(join(',', [$a, $b]));
}
