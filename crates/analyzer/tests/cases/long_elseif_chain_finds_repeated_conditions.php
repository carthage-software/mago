<?php

declare(strict_types=1);

function repeated_value(string $s, bool $flag): int
{
    if (!$flag) {
        return -1;
    } elseif ($s === 'v0') {
        return 0;
    } elseif ($s === 'v1') {
        return 1;
    } elseif ($s === 'v2') {
        return 2;
    } elseif ($s === 'v3') {
        return 3;
    } elseif ($s === 'v4') {
        return 4;
    } elseif ($s === 'v5') {
        return 5;
    } elseif ($s === 'v6') {
        return 6;
    } elseif ($s === 'v7') {
        return 7;
    } elseif ($s === 'v8') {
        return 8;
    } elseif ($s === 'v9') {
        return 9;
    } elseif ($s === 'v10') {
        return 10;
    } elseif ($s === 'v11') {
        return 11;
    } elseif ($s === 'v12') {
        return 12;
    } elseif ($s === 'v13') {
        return 13;
    } elseif ($s === 'v14') {
        return 14;
    } elseif ($s === 'v15') {
        return 15;
    } elseif ($s === 'v16') {
        return 16;
    } elseif ($s === 'v17') {
        return 17;
    } elseif ($s === 'v18') {
        return 18;
    } elseif ($s === 'v19') {
        return 19;
    } elseif ($s === 'v20') {
        return 20;
    } elseif ($s === 'v21') {
        return 21;
    } elseif ($s === 'v22') {
        return 22;
    } elseif ($s === 'v23') {
        return 23;
    } elseif ($s === 'v24') {
        return 24;
    } elseif ($s === 'v25') {
        return 25;
    } elseif ($s === 'v26') {
        return 26;
    } elseif ($s === 'v27') {
        return 27;
    } elseif ($s === 'v28') {
        return 28;
    } elseif ($s === 'v29') {
        return 29;
    } elseif ($s === 'v30') {
        return 30;
    } elseif ($s === 'v31') {
        return 31;
    } elseif ($s === 'v32') {
        return 32;
    } elseif ($s === 'v33') {
        return 33;
    } elseif ($s === 'v34') {
        return 34;
    } elseif ($s === 'v35') {
        return 35;
    } elseif ($s === 'v36') {
        return 36;
    } elseif ($s === 'v37') {
        return 37;
    } elseif ($s === 'v38') {
        return 38;
    } elseif ($s === 'v39') {
        return 39;
    } elseif ($s === 'v7') { // @mago-expect analysis:paradoxical-condition
        return 100;
    } elseif ($flag) { // @mago-expect analysis:redundant-condition(2)
        return 101;
    }

    return 102;
}

function read(): string
{
    return (string) rand(0, 9);
}

function reassigned_value(string $s): int
{
    if ($s === 'v0') {
        return 0;
    } elseif ($s === 'v1') {
        return 1;
    } elseif ($s === 'v2') {
        return 2;
    } elseif ($s === 'v3') {
        return 3;
    } elseif ($s === 'v4') {
        return 4;
    } elseif ($s === 'v5') {
        return 5;
    } elseif ($s === 'v6') {
        return 6;
    } elseif ($s === 'v7') {
        return 7;
    } elseif ($s === 'v8') {
        return 8;
    } elseif ($s === 'v9') {
        return 9;
    } elseif ($s === 'v10') {
        return 10;
    } elseif ($s === 'v11') {
        return 11;
    } elseif ($s === 'v12') {
        return 12;
    } elseif ($s === 'v13') {
        return 13;
    } elseif ($s === 'v14') {
        return 14;
    } elseif ($s === 'v15') {
        return 15;
    } elseif ($s === 'v16') {
        return 16;
    } elseif ($s === 'v17') {
        return 17;
    } elseif ($s === 'v18') {
        return 18;
    } elseif ($s === 'v19') {
        return 19;
    } elseif ($s === 'v20') {
        return 20;
    } elseif ($s === 'v21') {
        return 21;
    } elseif ($s === 'v22') {
        return 22;
    } elseif ($s === 'v23') {
        return 23;
    } elseif ($s === 'v24') {
        return 24;
    } elseif ($s === 'v25') {
        return 25;
    } elseif ($s === 'v26') {
        return 26;
    } elseif ($s === 'v27') {
        return 27;
    } elseif ($s === 'v28') {
        return 28;
    } elseif ($s === 'v29') {
        return 29;
    } elseif ($s === 'v30') {
        return 30;
    } elseif ($s === 'v31') {
        return 31;
    } elseif ($s === 'v32') {
        return 32;
    } elseif ($s === 'v33') {
        return 33;
    } elseif ($s === 'v34') {
        return 34;
    } elseif ($s === 'v35') {
        return 35;
    } elseif ($s === 'v36') {
        return 36;
    } elseif ($s === 'v37') {
        return 37;
    } elseif ($s === 'v38') {
        return 38;
    } elseif ($s === 'v39') {
        return 39;
    } elseif (($s = read()) === 'x') {
        return 100;
    } elseif ($s === 'v7') {
        return 101;
    }

    return 102;
}

function compound_condition(string $s, string $t): int
{
    if ($s === 'v0') {
        return 0;
    } elseif ($s === 'v1') {
        return 1;
    } elseif ($s === 'v2') {
        return 2;
    } elseif ($s === 'v3') {
        return 3;
    } elseif ($s === 'v4') {
        return 4;
    } elseif ($s === 'v5') {
        return 5;
    } elseif ($s === 'v6') {
        return 6;
    } elseif ($s === 'v7') {
        return 7;
    } elseif ($s === 'v8') {
        return 8;
    } elseif ($s === 'v9') {
        return 9;
    } elseif ($s === 'v10') {
        return 10;
    } elseif ($s === 'v11') {
        return 11;
    } elseif ($s === 'v12') {
        return 12;
    } elseif ($s === 'v13') {
        return 13;
    } elseif ($s === 'v14') {
        return 14;
    } elseif ($s === 'v15') {
        return 15;
    } elseif ($s === 'v16') {
        return 16;
    } elseif ($s === 'v17') {
        return 17;
    } elseif ($s === 'v18') {
        return 18;
    } elseif ($s === 'v19') {
        return 19;
    } elseif ($s === 'w' || $t === 'w') {
        return 20;
    } elseif ($s === 'v21') {
        return 21;
    } elseif ($s === 'v22') {
        return 22;
    } elseif ($s === 'v23') {
        return 23;
    } elseif ($s === 'v24') {
        return 24;
    } elseif ($s === 'v25') {
        return 25;
    } elseif ($s === 'v26') {
        return 26;
    } elseif ($s === 'v27') {
        return 27;
    } elseif ($s === 'v28') {
        return 28;
    } elseif ($s === 'v29') {
        return 29;
    } elseif ($s === 'v30') {
        return 30;
    } elseif ($s === 'v31') {
        return 31;
    } elseif ($s === 'v32') {
        return 32;
    } elseif ($s === 'v33') {
        return 33;
    } elseif ($s === 'v34') {
        return 34;
    } elseif ($s === 'v35') {
        return 35;
    } elseif ($s === 'v36') {
        return 36;
    } elseif ($s === 'v37') {
        return 37;
    } elseif ($s === 'v38') {
        return 38;
    } elseif ($s === 'v39') {
        return 39;
    } elseif ($s === 'v30') { // @mago-expect analysis:paradoxical-condition
        return 100;
    } elseif ($t === 'w') { // @mago-expect analysis:paradoxical-condition
        return 101;
    }

    return 102;
}
