<?php

declare(strict_types=1);

function written_by_a_switch(bool $show, ?int $value, int $case): void
{
    if ($show && $value !== null) {
        switch ($case) {
            case 1:
                $value = 'a';
                break;
            case 2:
                echo 'b';
        }
    }

    \Mago\confirm($value, 'int|null|string(\'a\')');
}

function not_written_by_a_case_that_returns(bool $show, ?int $value, int $case): void
{
    if ($show && $value !== null) {
        switch ($case) {
            case 1:
                $value = 'a';
                return;
        }
    }

    \Mago\confirm($value, 'int|null');
}

function written_by_a_foreach_value(bool $show, ?int $value): void
{
    if ($show && $value !== null) {
        foreach (['a'] as $value) {
            echo $value;
        }
    }

    \Mago\confirm($value, 'int|null|string(\'a\')');
}

function written_by_a_foreach_key(bool $show, ?int $value): void
{
    if ($show && $value !== null) {
        foreach (['k' => 1] as $value => $item) {
            echo $item;
        }
    }

    \Mago\confirm($value, 'int|null|string(\'k\')');
}

function written_by_a_match_arm(bool $show, ?int $value): void
{
    if ($show && $value !== null) {
        $result = match (rand(0, 1)) {
            0 => $value = 'a',
            default => 'b',
        };
        echo $result;
    }

    \Mago\confirm($value, 'int|null|string(\'a\')');
}

function written_by_a_ternary(bool $show, ?int $value): void
{
    if ($show && $value !== null) {
        echo rand(0, 1) === 1 ? $value = 'a' : 'b';
    }

    \Mago\confirm($value, 'int|null|string(\'a\')');
}

/** @throws RuntimeException */
function throws_inside_a_condition(): void
{
    throw new RuntimeException('a');
}

function written_by_a_catch(bool $show, ?int $value): void
{
    if ($show && $value !== null) {
        try {
            throws_inside_a_condition();
        } catch (RuntimeException $value) {
            echo 'a';
        }
    }

    \Mago\confirm($value, 'RuntimeException|int|null');
}
