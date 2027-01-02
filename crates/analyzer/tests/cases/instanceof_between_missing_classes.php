<?php

declare(strict_types=1);

/**
 * @mago-expect analysis:non-existent-class-like
 *
 * @param \Vendor\Record $record
 */
function read_status(mixed $record): mixed
{
    // @mago-expect analysis:non-existent-class-like
    if ($record instanceof \Vendor\Post) {
        return $record->status;
    }

    return null;
}
