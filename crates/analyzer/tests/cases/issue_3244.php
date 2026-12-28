<?php

declare(strict_types=1);

/** @param array{id: string} $row */
function null_on_the_right(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:docblock-type-contradiction
    if ($row['owner'] !== null) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}

/** @param array{id: string} $row */
function null_on_the_left(array $row): void
{
    // @mago-expect analysis:undefined-string-array-index
    // @mago-expect analysis:redundant-condition-given-docblock-type
    // @mago-expect analysis:docblock-type-contradiction
    if (null !== $row['owner']) {
    }

    // @mago-expect analysis:mixed-argument
    echo strlen($row['owner']);
}
