<?php

declare(strict_types=1);

namespace Issue3085;

enum Position
{
    case First;
    case Second;
}

function takes_position(Position $position): void
{
}

/**
 * @param list<Position> $resetPositions
 */
function stored_negated(array $resetPositions, bool $isPatched): void
{
    $isFirstTouched = $isPatched && !\in_array(Position::First, $resetPositions, true);

    if ($isFirstTouched) {
        takes_position(Position::First);
    }
}

/**
 * @param list<Position> $resetPositions
 */
function stored(array $resetPositions, bool $isPatched): void
{
    $isFirstReset = $isPatched && \in_array(Position::First, $resetPositions, true);

    if ($isFirstReset) {
        takes_position(Position::First);
    }
}

final class Labels
{
    public const string DEFAULT = 'default';

    /**
     * @param list<string> $labels
     */
    public function check(array $labels, bool $enabled): void
    {
        $hasDefault = $enabled && \in_array(self::DEFAULT, $labels, true);

        if ($hasDefault) {
            $this->takesString(self::DEFAULT);
        }
    }

    public function takesString(string $label): void
    {
    }
}
