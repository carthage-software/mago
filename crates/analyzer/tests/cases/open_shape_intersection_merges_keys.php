<?php

declare(strict_types=1);

/**
 * @param array{id: string, ...}&array{name: string, ...} $row
 */
function open_shape_intersection(array $row): string
{
    return $row['id'] . $row['name'];
}
