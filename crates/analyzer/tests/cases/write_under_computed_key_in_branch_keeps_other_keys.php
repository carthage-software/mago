<?php

declare(strict_types=1);

/**
 * @param array{theme: string} $def
 *
 * @return array<string, array<string, string>>
 */
function computed_key_write_in_branch(array $def, bool $file): array
{
    $hooks = [];
    $hooks[$def['theme']] = ['v' => 'b'];
    $hooks[$def['theme']]['path'] = 'd';
    if ($file) {
        $hooks[$def['theme']]['file'] = 'f';
    }

    $hooks[$def['theme']]['path'] .= '/templates';

    return $hooks;
}

/** @param array{a: array{b: string}} $def */
function nested_computed_key_write_in_branch(array $def, bool $file): string
{
    $hooks = ['z' => ['file' => 'z']];
    $hooks[$def['a']['b']] = ['file' => 'f', 'path' => 'd'];
    if ($file) {
        $hooks[$def['a']['b']]['x'] = 'f';
    }

    return $hooks[$def['a']['b']]['path'];
}
