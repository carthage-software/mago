<?php

declare(strict_types=1);

/** @param array{a: int, ...<string>} $x */
function shape_rest_value_type(array $x): void {}

/** @param array{a: int, ...<mixed>} $x */
function shape_rest_mixed(array $x): void {}

shape_rest_value_type(['a' => 1, 5 => 'five', 'b' => 'bee']);
shape_rest_mixed(['a' => 1, 5 => [], 'b' => 2]);
shape_rest_value_type(['a' => 1, 'b' => 2]);
