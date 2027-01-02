<?php

declare(strict_types=1);

final class NullsafeOperandsNode
{
    public string $key = 'k';
    public null|NullsafeOperandsNode $parent = null;
    public NullsafeOperandsNode $root;

    /** @var array<string, NullsafeOperandsNode> */
    public array $rows = [];

    public static int $count = 0;

    public function __construct()
    {
        $this->root = $this;
    }

    public function self(int $depth = 0): NullsafeOperandsNode
    {
        return $depth > 0 ? $this->root : $this;
    }

    public function fill(null|string &$out): void
    {
        $out = $this->key;
    }

    public static function size(string $key): int
    {
        return strlen($key);
    }
}

function nullsafe_operands_stop(): never
{
    exit();
}

function nullsafe_operands_offset(null|NullsafeOperandsNode $node): null|NullsafeOperandsNode
{
    return $node?->rows[$node->key];
}

function nullsafe_operands_parenthesized_offset(null|NullsafeOperandsNode $node): null|NullsafeOperandsNode
{
    return ($node?->rows)[$node->key];
}

function nullsafe_operands_second_link(null|NullsafeOperandsNode $node): null|string
{
    return $node?->parent?->rows[strtolower($node->parent->key)]->key;
}

function nullsafe_operands_coalesce(null|NullsafeOperandsNode $node): string
{
    return $node?->self()->rows[$node->key]->key ?? '';
}

function nullsafe_operands_static_call(null|NullsafeOperandsNode $node): null|int
{
    return $node?->root::size($node->key);
}

function nullsafe_operands_dynamic_method(null|NullsafeOperandsNode $node): mixed
{
    // @mago-expect analysis:string-member-selector
    return $node?->{$node->key}();
}

function nullsafe_operands_isset(null|NullsafeOperandsNode $node): string
{
    return isset($node?->rows[$node->key]) ? $node->key : '';
}

/** @return 0|1 */
function nullsafe_operands_argument_may_not_run(null|NullsafeOperandsNode $node): int
{
    $i = 0;
    $node?->self($i++);

    return $i;
}

/** @return 0|1 */
function nullsafe_operands_later_argument_may_not_run(null|NullsafeOperandsNode $node): int
{
    $i = 0;
    $node?->self()->self($i++);

    return $i;
}

/** @return 1 */
function nullsafe_operands_offset_may_not_run(null|NullsafeOperandsNode $node): int
{
    $i = 0;
    // @mago-expect analysis:possibly-undefined-int-array-index
    $_ = $node?->rows[(string) $i++];

    return $i; // @mago-expect analysis:invalid-return-statement
}

/** @return 1 */
function nullsafe_operands_argument_always_runs(NullsafeOperandsNode $node): int
{
    $i = 0;
    $node->self($i++);

    return $i;
}

function nullsafe_operands_reference_may_not_be_written(null|NullsafeOperandsNode $node): null|string
{
    $node?->fill($out); // @mago-expect analysis:reference-to-undefined-variable

    return $out; // @mago-expect analysis:possibly-undefined-variable
}

function nullsafe_operands_assignment_may_not_run(null|NullsafeOperandsNode $node): string
{
    $_ = $node?->rows[$key = $node->key];

    return $key; // @mago-expect analysis:possibly-undefined-variable
}

function nullsafe_operands_end_only_when_they_run(null|NullsafeOperandsNode $node): null
{
    $_ = $node?->rows[nullsafe_operands_stop()];

    return $node;
}

/** @return 0 */
function nullsafe_operands_never_run_on_null(): int
{
    $node = null;
    $i = 0;
    $_ = $node?->rows[(string) $i++];
    $_ = $node?->root->rows['a']->{(string) $i++};
    $_ = $node?->root::size((string) $i++);
    $_ = $node?->root::$count;
    $_ = $node?->self($i++)->self($i++);

    return $i;
}
