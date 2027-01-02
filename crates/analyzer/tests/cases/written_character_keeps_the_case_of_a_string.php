<?php

declare(strict_types=1);

namespace WrittenCharacterKeepsTheCaseOfAString;

/**
 * @param lowercase-string $word
 *
 * @return lowercase-string
 */
function lower(string $word): string
{
    $word[0] = 'z';

    return $word;
}

/**
 * @param array{w: uppercase-string} $row
 *
 * @return array{w: uppercase-string}
 */
function upper(array $row): array
{
    $row['w'][0] = 'Z';

    return $row;
}

/** @param lowercase-string $word */
function mixed_case(string $word): void
{
    $word[0] = 'Z';

    \Mago\confirm($word, 'non-empty-string');
}
