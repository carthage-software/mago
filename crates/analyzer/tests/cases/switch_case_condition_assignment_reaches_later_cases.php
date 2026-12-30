<?php

declare(strict_types=1);

function switch_case_condition_assignment_reaches_later_cases_check(): bool
{
    return true;
}

function switch_case_condition_assignment_reaches_later_cases_take(string $s): void
{
    echo $s;
}

function switch_case_condition_assignment_reaches_later_cases(): void
{
    switch (true) {
        case ($x = 's') && switch_case_condition_assignment_reaches_later_cases_check():
            return;
        default:
            switch_case_condition_assignment_reaches_later_cases_take($x);
    }
}

function switch_case_condition_assignment_reaches_next_case(int $i): void
{
    switch (true) {
        case ($y = 'a') && $i > 1:
            return;
        case $i > 0:
            switch_case_condition_assignment_reaches_later_cases_take($y);
            return;
    }
}
