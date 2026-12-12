<?php

declare(strict_types=1);

function string_offset_isset(string $text): bool
{
    // @mago-expect analysis:impossible-condition
    if (isset($text['name'])) {
        return true;
    }

    return empty($text['name']);
}

function string_offset_read(string $text): mixed
{
    // @mago-expect analysis:invalid-array-index
    return $text['name'];
}
