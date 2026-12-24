<?php

declare(strict_types=1);

/**
 * @param list<string> $values
 */
function array_spread_keeps_docblock_origin(array $values): void
{
    $copy = [...$values];
    // @mago-expect analysis:redundant-condition-given-docblock-type,redundant-condition-given-docblock-type
    if (array_is_list($copy)) {
        echo 1;
    }
}
