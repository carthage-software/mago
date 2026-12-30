<?php

declare(strict_types=1);

/**
 * @phpstan-type Pair<A, B = A> array{A, B}
 * @phpstan-type Tree<T> array{value: T, children: list<Tree<T>>}
 * @phpstan-type Maybe<T> T|null
 * @phpstan-type Keys<T of int|string> list<T>
 * @phpstan-type Both<T> Pair<Maybe<T>, list<T>>
 * @phpstan-type Growing<T> array{0: T, 1: Growing<list<T>>|null}
 * @phpstan-type Id int
 */
final class Types
{
    /** @param Pair<int, string> $pair */
    public function arguments(array $pair): void
    {
        \Mago\confirm($pair, 'array{0: int, 1: string}');
    }

    /** @param Pair<int> $pair */
    public function default(array $pair): void
    {
        \Mago\confirm($pair, 'array{0: int, 1: int}');
    }

    /** @param Tree<int> $tree */
    public function recursive(array $tree): void
    {
        \Mago\confirm($tree['children'][0]['children'][0]['value'] ?? null, 'int|null');
    }

    /** @param Maybe<Maybe<int>> $value */
    public function nested(null|int $value): void
    {
        \Mago\confirm($value, 'int|null');
    }

    /** @param Both<int> $both */
    public function composed(array $both): void
    {
        \Mago\confirm($both, 'array{0: int|null, 1: list<int>}');
    }

    /**
     * @template T
     *
     * @param T $value
     *
     * @return Pair<T, list<T>>
     */
    public function pair(mixed $value): array
    {
        return [$value, [$value]];
    }

    /**
     * @template T
     *
     * @param Pair<T, T> $pair
     *
     * @return T
     */
    public function first(array $pair): mixed
    {
        return $pair[0];
    }

    /** @param Tree<int|string> $tree */
    public function wide(array $tree): void
    {
        /** @mago-expect analysis:possibly-invalid-argument */
        $this->narrow($tree);
    }

    /** @param Tree<int> $tree */
    public function narrow(array $tree): void
    {
        $this->wide($tree);
    }

    /** @param Growing<int|string> $growing */
    public function growing(array $growing): void {}

    /** @param Growing<int> $growing */
    public function growing_narrow(array $growing): void
    {
        $this->growing($growing);
    }

    /**
     * @mago-expect analysis:invalid-template-parameter
     *
     * @param Keys<float> $keys
     */
    public function outside_bound(array $keys): void {}

    /**
     * @mago-expect analysis:excess-template-parameter
     *
     * @param Pair<int, int, int> $pair
     */
    public function too_many(array $pair): void {}

    /**
     * @mago-expect analysis:missing-template-parameter
     *
     * @param Pair $pair
     */
    public function too_few(array $pair): void {}

    /**
     * @mago-expect analysis:excess-template-parameter
     *
     * @param Id<int> $id
     */
    public function not_generic(int $id): void {}
}

/**
 * @phpstan-import-type Pair from Types
 * @phpstan-import-type Tree from Types as Node
 */
final class User
{
    /** @var Pair<bool, Node<string>> */
    public array $pair = [true, ['value' => 'a', 'children' => []]];

    /** @param Node<string> $node */
    public function read(array $node, Types $types): void
    {
        \Mago\confirm($node['children'][0]['value'] ?? null, 'null|string');
        \Mago\confirm($types->pair(1), 'array{0: int(1), 1: list<int(1)>}');
        \Mago\confirm($types->first([1, 2]), 'int(1)|int(2)');

        /** @mago-expect analysis:possibly-invalid-argument */
        $types->arguments([1, 2]);
        $types->recursive(['value' => 1, 'children' => [['value' => 2, 'children' => []]]]);
    }
}
