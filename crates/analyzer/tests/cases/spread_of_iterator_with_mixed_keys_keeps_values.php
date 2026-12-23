<?php

declare(strict_types=1);

/**
 * @param Iterator<mixed, string> $iterator
 */
function spread_of_iterator_with_mixed_keys_keeps_values(Iterator $iterator): ?string
{
    // @mago-expect analysis:invalid-array-element-key
    $values = [...$iterator];

    return $values[0] ?? null;
}
