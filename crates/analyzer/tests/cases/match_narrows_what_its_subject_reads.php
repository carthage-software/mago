<?php

declare(strict_types=1);

final class MatchSubjectSteps
{
    public int $steps = 0;

    public function __construct(
        private readonly ?string $name,
    ) {}

    /** @mutation-free */
    public function name(): ?string
    {
        return $this->name;
    }

    /** @return list<mixed> */
    public function of_a_method(): array
    {
        return [match ($this->name()) {
            null => \Mago\confirm($this->name(), 'null'),
            'patch' => \Mago\confirm($this->name(), "string('patch')"),
            default => \Mago\confirm($this->name(), 'string'),
        }];
    }

    public function of_an_incremented_property(): string
    {
        return match (++$this->steps) {
            1 => 'one',
            2 => 'two',
            default => 'many',
        };
    }
}

/**
 * @param array<string> $items
 *
 * @return list<mixed>
 */
function match_on_a_call(array $items, string $text): array
{
    return [
        match (count($items)) {
            0 => \Mago\confirm($items, 'array{}'),
            default => \Mago\confirm($items, 'non-empty-array<array-key, string>'),
        },
        match (strlen($text)) {
            0 => \Mago\confirm($text, "string('')"),
            default => \Mago\confirm($text, 'non-empty-string'),
        },
    ];
}

function match_on_an_increment(int $number): string
{
    $name = match (++$number) {
        1 => 'one',
        default => 'other',
    };

    $count = 0;
    $name .= match (++$count) {
        // @mago-expect analysis:match-arm-always-true
        1 => 'one',
        // @mago-expect analysis:unreachable-match-default-arm
        default => 'other',
    };
    \Mago\confirm($count, 'int(1)');

    return $name;
}

/** @param list<string> $names */
function match_on_an_incremented_index(array $names): int
{
    $index = 0;
    $length = match ($names[++$index] ?? '') {
        'a' => $index,
        'b' => $index + 1,
        default => 0,
    };
    \Mago\confirm($index, 'int(1)');

    return $length;
}
