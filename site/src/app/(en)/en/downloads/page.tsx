import { permanentRedirect } from "next/navigation";

export default function EnDownloadsRedirectPage() {
  permanentRedirect("/downloads");
}
