<?php

declare(strict_types=1);

final class Box
{
    public mixed $value = null;

    public null|Box $next = null;

    public null|string $name = null;

    /** @var array<string, mixed> */
    public array $map = [];

    public static mixed $shared = null;

    public function text(): string
    {
        return 'text';
    }

    /** @mutation-free */
    public function stable(): mixed
    {
        return $this->value;
    }

    public function pushed(string $word): static
    {
        /** @var list<string> $this->map['words'] */
        $this->map['words'][] = $word;

        return $this;
    }

    /** @return list<string> */
    public function words(): array
    {
        /** @var list<string> $this->map['words'] */
        return $this->map['words'] ?? [];
    }

    public function own(): string
    {
        /** @var string $this->value */
        $length = strlen($this->value);

        return $this->value . $this->text() . $length;
    }

    public function own_written(mixed $value): string
    {
        /** @var string $this->value */
        $this->value = $value;

        return $this->value . $this->text();
    }
}

function returned(Box $box): string
{
    /** @var string $box->value */
    return $box->value;
}

function keeps_the_type_of_the_variable(Box $box): string
{
    /** @var string $box->value, which the caller checked */
    $length = strlen($box->value);

    return $box->text() . $length;
}

function stable_method(Box $box): string
{
    /** @var string $box->stable() */
    return $box->stable();
}

function psalm_tag(Box $box): string
{
    /** @psalm-var string $box->value */
    return $box->value;
}

function narrows_a_declared_type(Box $box): string
{
    /** @var string $box->name */
    return $box->name;
}

function through_another_property(Box $box): string
{
    /**
     * @var Box $box->next
     * @var string $box->next->value
     */
    return $box->next->value;
}

function nullsafe(null|Box $box): null|string
{
    /** @var string|null $box?->value */
    return $box?->value;
}

function written(Box $box, mixed $value): string
{
    /** @var string $box->value */
    $box->value = $value;

    return $box->value . $box->text();
}

function written_with_another_type(Box $box): void
{
    /** @var list<string> $box->value */ // @mago-expect analysis:docblock-type-mismatch
    $box->value = 5;
}

function known_to_be_another_type(Box $box): int
{
    $box->value = 5;

    /** @var string $box->value */ // @mago-expect analysis:docblock-type-mismatch
    return strlen($box->value);
}

function written_by_an_operator(Box $box): int
{
    /** @var int $box->value */
    $box->value ??= 1;

    return $box->value;
}

/** @param array{mixed, mixed} $pair */
function written_by_destructuring(array $pair, Box $box): string
{
    /** @var string $box->value */
    [$box->value, $_] = $pair;

    return $box->value;
}

/** @param array<mixed> $items */
function written_by_a_loop(array $items, Box $box): string
{
    $text = '';
    /** @var string $box->value */
    foreach ($items as $box->value) {
        $text .= $box->value;
    }

    return $text;
}

function written_with_an_empty_array(Box $box): int
{
    /** @var array<string, int> $box->value */
    $box->value = [];

    return count($box->value);
}

/** @param array<string, mixed> $map */
function string_key(array $map): string
{
    /** @var string $map['key'] */
    $text = $map['key'];

    return $text . count($map);
}

/** @param array<string, mixed> $map */
function double_quoted_key(array $map): string
{
    /** @var string $map["key"] */
    return $map['key'];
}

/** @param array<string, mixed> $map */
function escaped_keys(array $map): string
{
    /**
     * @var string $map['it\'s']
     * @var string $map["a\\b"]
     */
    return $map["it's"] . $map['a\b'];
}

/** @param array<string, mixed> $map */
function written_key(array $map, mixed $value): string
{
    /** @var string $map['key'] */
    $map['key'] = $value;

    return $map['key'] . count($map);
}

/** @param list<Box> $boxes */
function variable_key(array $boxes, int $i): string
{
    /** @var string $boxes[$i]->value */
    return $boxes[$i]->value;
}

/** @param array<int, array<int, mixed>> $grid */
function two_keys(array $grid, int $i): string
{
    /** @var string $grid[$i][0] */
    return $grid[$i][0];
}

/** @param array{key: mixed} $shape */
function key_of_a_shape(array $shape): string
{
    /** @var string $shape['key'] */
    return $shape['key'];
}

/** @param array<int, mixed> $row */
function forgotten_with_its_key(array $row, int $i): string
{
    /** @var string $row[$i] */
    $length = strlen($row[$i]);
    $i++;

    return $row[$i] . $length; // @mago-expect analysis:mixed-operand
}

function key_of_a_property(Box $box): string
{
    /** @var string $box->map['key'] */
    return $box->map['key'];
}

/** @param list<Box> $boxes */
function in_a_loop(array $boxes): string
{
    $text = '';
    foreach ($boxes as $box) {
        /** @var string $box->value */
        $text .= $box->value;
    }

    return $text;
}

function in_a_condition(Box $box): string
{
    /** @var string $box->value */
    if ($box->value === '') {
        return 'empty';
    }

    return $box->value;
}

function forgotten_after_a_call(Box $box): string
{
    /** @var string $box->value */
    $length = strlen($box->value);
    change($box);

    return $box->value . $length; // @mago-expect analysis:mixed-operand
}

function change(Box $box): void
{
    $box->value = 1;
}

function of_an_unknown_variable(): void
{
    /** @var string $missing->value */
    echo $missing->value; // @mago-expect analysis:undefined-variable,mixed-property-access,mixed-argument
}

function documented_parameter(
    /** @var string $box->value */
    Box $box,
): string {
    return $box->text();
}

function spaced_description(mixed $box): string
{
    /** @var Box $box -> the box */
    return $box->text();
}

function bracketed_description(mixed $box): string
{
    /** @var Box $box [the box] */
    return $box->text();
}
