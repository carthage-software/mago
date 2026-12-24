<?php

declare(strict_types=1);

/**
 * @param non-empty-array<"from", bool> $a
 * @return array{from: bool}
 */
function literal_shape_p1(array $a): array { return $a; }

/**
 * @param non-empty-array<"from", bool> $a
 * @return array{from?: bool}
 */
function literal_shape_p2(array $a): array { return $a; }

/**
 * @param array<"from", bool> $a
 * @return array{from?: bool}
 */
function literal_shape_p3(array $a): array { return $a; }

/**
 * @param non-empty-array<"from"|"to", bool> $a
 * @return non-empty-array{from?: bool, to?: bool}
 */
function literal_shape_p4(array $a): array { return $a; }

/**
 * @param array<"from", bool> $a
 * @return array{from: bool}
 */
function literal_shape_p5(array $a): array {
    // @mago-expect analysis:invalid-return-statement
    return $a;
}

/**
 * @param non-empty-array<"from"|"to", bool> $a
 * @return array{from: bool, to?: bool}
 */
function literal_shape_p7(array $a): array {
    // @mago-expect analysis:invalid-return-statement
    return $a;
}

/**
 * @param array<"from"|"to", bool> $a
 * @return array{from?: int}
 */
function literal_shape_p8(array $a): array {
    // @mago-expect analysis:invalid-return-statement
    return $a;
}
