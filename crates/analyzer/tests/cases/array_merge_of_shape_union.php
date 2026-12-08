<?php

declare(strict_types=1);

/**
 * @param array{type: 'a', a: int}|array{type: 'b', b: string} $event
 *
 * @return 'a'|'b'
 */
function merged_type(array $event): string
{
    $merged = array_merge($event, ['z' => 1]);

    return $merged['type'];
}

/**
 * @param array{type: 'a', a: int}|array{type: 'b', b: string} $event
 *
 * @return 'a'|'b'
 */
function replaced_type(array $event): string
{
    return array_replace($event, ['z' => 1])['type'];
}
