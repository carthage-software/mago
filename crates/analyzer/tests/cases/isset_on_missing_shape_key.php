<?php

declare(strict_types=1);

final class IssetOnMissingShapeKey
{
}

function isset_on_missing_shape_key_make(?IssetOnMissingShapeKey $current): IssetOnMissingShapeKey
{
    return $current ?? new IssetOnMissingShapeKey();
}

/**
 * @param list<array{code: string, type: string}> $rows
 */
function isset_on_missing_shape_key(array $rows): void
{
    $data = [];
    foreach ($rows as $row) {
        $key = $row['type'];
        if (!isset($data[$key])) {
            $data[$key] = ['type' => $row['type']];
        }

        $current = null;
        if (isset($data[$key]['applied'][$row['code']])) {
            $current = $data[$key]['applied'][$row['code']];
        }

        $data[$key]['applied'][$row['code']] = isset_on_missing_shape_key_make($current);
    }
}
