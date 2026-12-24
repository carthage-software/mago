<?php

declare(strict_types=1);

/**
 * @param array<string, ?string> $values
 *
 * @return array{k: null, ...<string, ?string>}
 */
function null_offset_of_generic_array_may_be_missing(array $values): array
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    if ($values['k'] === null) {
        // @mago-expect analysis:invalid-return-statement
        return $values;
    }

    return ['k' => null];
}
