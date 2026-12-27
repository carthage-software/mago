<?php

declare(strict_types=1);

/**
 * @phpstan-type Name string
 */
final class Names {}

/**
 * @template T of Row
 *
 * @phpstan-type Row array{id: int, tags: Tags}
 * @phpstan-type Tags list<string>
 * @phpstan-type Two<A, B = A> array{A, B}
 *
 * @phpstan-import-type Name from Names
 *
 * @param T $row
 * @param Two<int, T> $two
 * @param Name $name
 *
 * @return Row
 */
function select(array $row, array $two, string $name): array
{
    \Mago\confirm($two[0], 'int');
    \Mago\confirm($name, 'string');

    /** @var Row $other */
    $other = $two[1];
    \Mago\confirm($other, "array{'id': int, 'tags': list<string>}");

    return $row;
}

/**
 * @template K of array-key
 * @template V
 *
 * @phpstan-type Entry<X> array{key: K, value: X}
 *
 * @param array<K, V> $values
 *
 * @return list<Entry<V>>
 */
function entries(array $values): array
{
    $entries = [];
    foreach ($values as $key => $value) {
        $entries[] = ['key' => $key, 'value' => $value];
    }

    return $entries;
}

/**
 * @phpstan-type Two<A, B> array{A, B}
 *
 * @param Two<int> $two
 */
function too_few(array $two): void {}

final class Reader
{
    /**
     * @phpstan-type Shape array{x: int}
     *
     * @param Shape $shape
     */
    public function read(array $shape): int
    {
        $outer =
            /** @param Shape $inner */
            static function (array $inner): int {
                $count = /** @param list<Shape> $shapes */ fn(array $shapes): int => count($shapes);

                return $inner['x'] + $count([$inner]);
            };

        /** @mago-expect analysis:possibly-invalid-argument */
        $outer(['x' => 'a']);

        return $outer($shape);
    }
}

\Mago\confirm(entries(['a' => 1.5]), "list<array{'key': string('a'), 'value': float(1.5)}>");
select(['id' => 1, 'tags' => ['a']], [1, ['id' => 1, 'tags' => ['a']]], 'name');
