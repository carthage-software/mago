<?php

declare(strict_types=1);

final class BranchClauseJob
{
    public string $status = 'new';

    public function finish(): void
    {
        $this->status = 'failed';
    }
}

function branch_clause_status(BranchClauseJob $job, bool $finish): string
{
    if ($job->status === 'failed') {
        return 'failed early';
    }

    if ($finish) {
        $job->finish();
    }

    if ($job->status === 'failed') {
        return 'failed late';
    }

    return $job->status;
}
