<?php

declare(strict_types=1);

function for_initializer_reassigns_a_parameter_in_nested_loops(?int $x, mixed $z): void
{
    while (!$x || is_string($z)) {
        // @mago-expect analysis:redundant-logical-operation
        for ($i = 0, $x = null; $i < 3 && $x === null || $x === null && $x === false; $i++) {
            // @mago-expect analysis:impossible-condition
            for ($i = 0, $z = null; $i < 3 && ($z = null) !== null; $i++) {
            }
        }
    }
}
