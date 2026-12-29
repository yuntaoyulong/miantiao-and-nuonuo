package io.github.yuntaoyulong.pawsprint;

/** Run on a JVM, with no phone or Android dependencies. */
public final class PetMotionTest {
    private static void check(boolean ok, String failure) {
        if (!ok) throw new AssertionError(failure);
    }

    private static int row(PetMotion pet, long now) {
        int cell = pet.cell(now);
        int wait = pet.delay(now);
        check(cell >= 0 && cell < 44 * 8, "atlas bounds: " + cell);
        check(wait > 0 && wait <= 1000, "timer: " + wait);
        check(pet.cell(now) == cell, "repeated callback changed pose at " + now);
        return cell / 8;
    }

    private static void directionsAndLanding() {
        int[] x = {1, 1, 0, -1, -1, -1, 0, 1};
        int[] y = {0, 1, 1, 1, 0, -1, -1, -1};
        int[] step = {0, 72, 154, 248, 356, 479, 620, 780};
        for (int f = 0; f < 8; f++) {
            PetMotion pet = new PetMotion(0);
            pet.begin(0);
            for (int t = 10; t <= 400; t += 10) pet.move(x[f] * 2, y[f] * 2, t);
            check(row(pet, 400) == f, "walk direction " + f);
            for (int t = 410; t <= 800; t += 10) pet.move(x[f] * 10, y[f] * 10, t);
            pet.release(800);
            check(row(pet, 800) == f + 8, "run direction " + f);
            check(row(pet, 1299) == f + 8, "sprint tail " + f);
            for (int col = 0; col < 8; col++) {
                check(pet.cell(1300 + step[col]) == (25 + f) * 8 + col, "landing " + f);
            }
            check(pet.cell(2180) == 16 * 8 + f, "settled " + f);
        }
    }

    private static void turnsAndPauses() {
        PetMotion pet = new PetMotion(0);
        pet.begin(0);
        pet.move(-4, 0, 20);
        pet.move(4, 0, 40);
        pet.release(40);
        for (int i = 0; i < 4; i++) {
            check(pet.cell(40 + i * 30) == 16 * 8 + (5 + i) % 8, "pivot " + i);
        }
        check(row(pet, 160) == 25, "walk should finish facing east");
        check(row(pet, 1000) == 25 && row(pet, 1100) == 16, "walk duration");

        pet.begin(2000);
        pet.move(-12, 0, 2000);
        pet.move(-12, 0, 2000);
        check(row(pet, 2000) == 12, "coalesced touches");
        check(row(pet, 15000) == 16, "finger held in place");
        pet.release(15000);
        check(row(pet, 15000) == 16, "late release replayed stride");
        pet.move(0, -1, 16000);
        pet.release(16000);
        check(row(pet, 16100) == 16, "tiny adjustment");
    }

    private static void restAndWake() {
        PetMotion pet = new PetMotion(0);
        int[] scenes = {17, 40, 41, 42};
        for (int i = 0; i < 8; i++) {
            long t = i * 15000L;
            pet.idle(t);
            check(row(pet, t) == 16, "idle");
            check(row(pet, t + 1500) == scenes[i % 4], "repeated idle scene");
            int nap = i % 2 == 0 ? 24 : 43;
            check(pet.cell(t + 8000) == nap * 8, "sleep timing");
            check(pet.cell(t + 9260) == nap * 8 + 6, "breathing");
            check(pet.delay(t + 9260) == 900, "sleep power saving");
            check(pet.cell(t + 10160) == nap * 8 + 7, "breathing");
            pet.begin(t + 10200);
            check(row(pet, t + 10200) == 16, "wake on touch");
        }
        pet.idle(120000);
        check(row(pet, 1L << 44) == 24, "long gap");
    }

    private static void menu() {
        PetMotion pet = new PetMotion(0);
        pet.play(23, 0);
        check(pet.cell(0) == 23 * 8, "dinner start");
        check(pet.cell(1500) == 23 * 8 + 3, "second bite");
        check(row(pet, 4800) == 20, "greet after dinner");
        check(row(pet, 8000) == 24, "nap after dinner");
        pet.play(21, 9000);
        check(row(pet, 10359) == 21 && row(pet, 10360) == 22, "chase and play");
        pet.play(24, 11000);
        check(row(pet, 60000) == 24, "explicit sleep");
        pet.play(35, 60000);
        check(row(pet, 60759) == 35 && row(pet, 60760) == 16, "high five");
        pet.play(38, 61000);
        pet.move(12, 0, 61100);
        check(row(pet, 61100) == 8, "drag interrupts action");
        for (int r = 0; r < 44; r++) {
            long start = 62000 + r * 12000L;
            pet.play(r, start);
            check(row(pet, start) == r, "wrong selected row " + r);
            for (long t = start; t < start + 12000; t += pet.delay(t)) row(pet, t);
        }
    }

    public static void main(String[] args) {
        directionsAndLanding();
        turnsAndPauses();
        restAndWake();
        menu();
        System.out.println("PetMotion OK: 8 headings, turns, landing, sleep, all 44 rows");
    }
}
