<?php

declare(strict_types=1);

final class TargetOperandsEvaluatedOnceCounter
{
    public int $count = 0;
    public static int $total = 0;
}

/**
 * @param 1 $value
 */
function target_operands_evaluated_once_expect_one(int $value): void
{
    echo $value;
}

/**
 * @param 3 $value
 */
function target_operands_evaluated_once_expect_three(int $value): void
{
    echo $value;
}

/**
 * @param list<'count'> $names
 * @param list<class-string<TargetOperandsEvaluatedOnceCounter>> $classes
 */
function target_operands_evaluated_once(TargetOperandsEvaluatedOnceCounter $counter, array $names, array $classes): void
{
    $i = 0;
    $counter->{$names[$i++]}++;
    target_operands_evaluated_once_expect_one($i);

    $j = 0;
    $counter->{$names[$j++]} += 1;
    target_operands_evaluated_once_expect_one($j);

    $k = 0;
    $classes[$k++]::$total++;
    target_operands_evaluated_once_expect_one($k);

    $l = 0;
    $classes[$l++]::$total -= 1;
    target_operands_evaluated_once_expect_one($l);

    $m = 0;
    $grid = [[1, 2], [3, 4]];
    $grid[$m++][$m]++;
    target_operands_evaluated_once_expect_three($grid[0][1]);
}
